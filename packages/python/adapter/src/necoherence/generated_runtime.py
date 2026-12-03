# SPDX-FileCopyrightText: 2026 barineco
# SPDX-License-Identifier: MIT

from __future__ import annotations

import base64
import hashlib
import zlib
from collections.abc import Callable, Mapping, Sequence
from dataclasses import dataclass
from typing import Any, TypeAlias

from . import network_effect as _network
from . import semantic_composition as _composition
from . import semantic_execution as _execution
from . import signature_values as _values
from .signature_values import (
    ABSENT,
    NO_BRANCH_SELECTED,
    Absent,
    PresentValue,
    ValueFailure,
    select_union_branch,
    withMember,
    wrapDecode,
    wrapEncode,
)
from .type_signatures import (
    AdmissionFailure,
    CheckedSignatureGeneration,
    DefinitionKind,
    ExpectedSignatureBasis,
    MaterializationLookup,
    MaterializationManifest,
    Materialized,
    MaterializedDefinition,
    NotMaterialized,
    UnknownTarget,
    admit_signature_generation,
)

DEFAULT_MAX_DECOMPRESSED_BYTES: int = 64 * 1024 * 1024


class CompressedGraphFailure(Exception):
    pass


class CompressedAssetDigestMismatch(CompressedGraphFailure):
    def __init__(self, expected: str, actual: str) -> None:
        self.expected = expected
        self.actual = actual
        super().__init__(f"asset digest mismatch: expected {expected}, actual {actual}")


class CompressedDecompressionFailure(CompressedGraphFailure):
    def __init__(self, detail: str) -> None:
        self.detail = detail
        super().__init__(f"decompression failure: {detail}")


class CompressedSizeLimitExceeded(CompressedGraphFailure):
    def __init__(self, limit: int, observed: int) -> None:
        self.limit = limit
        self.observed = observed
        super().__init__(f"size limit exceeded: limit {limit}, observed {observed}")


class CompressedInvalidUtf8(CompressedGraphFailure):
    def __init__(self, detail: str) -> None:
        self.detail = detail
        super().__init__(f"invalid utf-8: {detail}")


class CompressedGenerationFailure(CompressedGraphFailure):
    def __init__(self, cause: AdmissionFailure) -> None:
        self.cause = cause
        super().__init__(str(cause))


def compressed_graph_sha256(data: bytes) -> str:
    if not isinstance(data, (bytes, bytearray, memoryview)):
        raise TypeError("bytes required")
    return hashlib.sha256(data).hexdigest()


def gunzip_single_member(
    compressed: bytes,
    max_bytes: int = DEFAULT_MAX_DECOMPRESSED_BYTES,
) -> bytes:
    if not isinstance(compressed, (bytes, bytearray, memoryview)):
        raise TypeError("bytes required")
    if isinstance(max_bytes, bool) or not isinstance(max_bytes, int) or max_bytes < 0:
        raise ValueError("max_bytes must be a non-negative integer")
    raw = bytes(compressed)
    n = len(raw)
    if n < 18:
        raise CompressedDecompressionFailure("gzip input too short")
    if raw[0] != 0x1F or raw[1] != 0x8B:
        raise CompressedDecompressionFailure("invalid gzip magic")
    if raw[2] != 8:
        raise CompressedDecompressionFailure("unsupported gzip compression method")
    flg = raw[3]
    if (flg & 0xE0) != 0:
        raise CompressedDecompressionFailure("reserved gzip header flags set")
    pos = 10
    if (flg & 0x04) != 0:
        if pos + 2 > n:
            raise CompressedDecompressionFailure("truncated gzip extra length")
        xlen = int.from_bytes(raw[pos : pos + 2], "little")
        pos += 2 + xlen
        if pos > n:
            raise CompressedDecompressionFailure("truncated gzip extra field")
    if (flg & 0x08) != 0:
        zero = raw.find(b"\x00", pos)
        if zero < 0:
            raise CompressedDecompressionFailure("unterminated gzip filename")
        pos = zero + 1
    if (flg & 0x10) != 0:
        zero = raw.find(b"\x00", pos)
        if zero < 0:
            raise CompressedDecompressionFailure("unterminated gzip comment")
        pos = zero + 1
    if (flg & 0x02) != 0:
        if pos + 2 > n:
            raise CompressedDecompressionFailure("truncated gzip header crc16")
        expected_hcrc = zlib.crc32(raw[:pos]) & 0xFFFF
        observed_hcrc = int.from_bytes(raw[pos : pos + 2], "little")
        if observed_hcrc != expected_hcrc:
            raise CompressedDecompressionFailure("gzip header crc16 mismatch")
        pos += 2

    try:
        dec = zlib.decompressobj(wbits=-15)
        out = dec.decompress(raw[pos:], max_bytes + 1)
        if len(out) > max_bytes:
            raise CompressedSizeLimitExceeded(max_bytes, len(out))
        if dec.unconsumed_tail:
            extra = dec.decompress(dec.unconsumed_tail, 1)
            if len(out) + len(extra) > max_bytes:
                raise CompressedSizeLimitExceeded(max_bytes, len(out) + len(extra))
            out += extra
        tail = dec.flush()
        if len(out) + len(tail) > max_bytes:
            raise CompressedSizeLimitExceeded(max_bytes, len(out) + len(tail))
        out += tail
    except CompressedSizeLimitExceeded:
        raise
    except zlib.error as error:
        raise CompressedDecompressionFailure(str(error)) from None

    if not dec.eof:
        raise CompressedDecompressionFailure("truncated deflate stream")
    unused = dec.unused_data
    if len(unused) < 8:
        raise CompressedDecompressionFailure("truncated gzip trailer")
    if len(unused) > 8:
        raise CompressedDecompressionFailure("trailing bytes or multi-member gzip stream rejected")
    expected_crc = int.from_bytes(unused[:4], "little")
    expected_isize = int.from_bytes(unused[4:8], "little")
    actual_crc = zlib.crc32(out) & 0xFFFFFFFF
    if actual_crc != expected_crc:
        raise CompressedDecompressionFailure("gzip crc32 mismatch")
    actual_isize = len(out) & 0xFFFFFFFF
    if actual_isize != expected_isize:
        raise CompressedDecompressionFailure("gzip isize mismatch")
    return out


def admit_compressed_signature_generation(
    expected_basis: ExpectedSignatureBasis,
    expected_asset_sha256: str,
    compressed_bytes: bytes,
    *,
    max_bytes: int = DEFAULT_MAX_DECOMPRESSED_BYTES,
) -> CheckedSignatureGeneration:
    actual = compressed_graph_sha256(compressed_bytes)
    if actual != expected_asset_sha256:
        raise CompressedAssetDigestMismatch(expected_asset_sha256, actual)
    raw = gunzip_single_member(compressed_bytes, max_bytes)
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError as error:
        raise CompressedInvalidUtf8(str(error)) from None
    try:
        return admit_signature_generation(expected_basis, text)
    except AdmissionFailure as error:
        raise CompressedGenerationFailure(error) from None


_PYTHON_KEYWORDS: frozenset[str] = frozenset(
    {
        "False",
        "None",
        "True",
        "and",
        "as",
        "assert",
        "async",
        "await",
        "break",
        "class",
        "continue",
        "def",
        "del",
        "elif",
        "else",
        "except",
        "finally",
        "for",
        "from",
        "global",
        "if",
        "import",
        "in",
        "is",
        "lambda",
        "nonlocal",
        "not",
        "or",
        "pass",
        "raise",
        "return",
        "try",
        "while",
        "with",
        "yield",
    }
)

_RESERVED_ATTRIBUTES: frozenset[str] = frozenset(
    {"self", "cls", "extras", "order", "branch", "value", "type_id", "outcome_id"}
)


def python_field_attribute(wire_name: str) -> str:
    cleaned = "".join(ch if (ch.isascii() and (ch.isalnum() or ch == "_")) else "_" for ch in wire_name)
    if not cleaned:
        cleaned = "field"
    elif cleaned[0].isdigit() or cleaned[0] == "_":
        cleaned = f"field_{cleaned}"
    if cleaned in _PYTHON_KEYWORDS or cleaned in _RESERVED_ATTRIBUTES:
        cleaned = f"{cleaned}_"
    return cleaned


def python_field_attributes(wire_names: Sequence[str]) -> tuple[tuple[str, str], ...]:
    used: set[str] = set()
    result: list[tuple[str, str]] = []
    for wire in wire_names:
        base = python_field_attribute(wire)
        candidate = base
        suffix = 2
        while candidate in used:
            candidate = f"{base}_{suffix}"
            suffix += 1
        used.add(candidate)
        result.append((wire, candidate))
    return tuple(result)


class GeneratedRecord:
    __slots__ = ("_type_id", "_fields", "_extras", "_order", "_outcome_id")

    def __init__(
        self,
        type_id: str,
        fields: Mapping[str, Any],
        *,
        extras: Sequence[tuple[str, Any]] = (),
        order: Sequence[str] = (),
        outcome_id: str | None = None,
    ) -> None:
        object.__setattr__(self, "_type_id", type_id)
        object.__setattr__(self, "_fields", dict(fields))
        object.__setattr__(self, "_extras", tuple(extras))
        object.__setattr__(self, "_order", tuple(order))
        object.__setattr__(self, "_outcome_id", outcome_id)

    @property
    def type_id(self) -> str:
        return object.__getattribute__(self, "_type_id")  # type: ignore[no-any-return]

    @property
    def extras(self) -> tuple[tuple[str, Any], ...]:
        return object.__getattribute__(self, "_extras")  # type: ignore[no-any-return]

    @property
    def order(self) -> tuple[str, ...]:
        return object.__getattribute__(self, "_order")  # type: ignore[no-any-return]

    @property
    def outcome_id(self) -> str | None:
        return object.__getattribute__(self, "_outcome_id")  # type: ignore[no-any-return]

    def __getattr__(self, name: str) -> Any:
        fields: dict[str, Any] = object.__getattribute__(self, "_fields")
        if name in fields:
            return fields[name]
        raise AttributeError(name)

    def __setattr__(self, name: str, value: Any) -> None:
        raise AttributeError("GeneratedRecord is immutable")

    def __delattr__(self, name: str) -> None:
        raise AttributeError("GeneratedRecord is immutable")

    def __eq__(self, other: object) -> bool:
        if not isinstance(other, GeneratedRecord):
            return False
        return (
            self.type_id == other.type_id
            and self.outcome_id == other.outcome_id
            and object.__getattribute__(self, "_fields") == object.__getattribute__(other, "_fields")
            and self.extras == other.extras
        )

    def __repr__(self) -> str:
        fields: dict[str, Any] = object.__getattribute__(self, "_fields")
        return f"GeneratedRecord(type_id={self.type_id!r}, fields={fields!r}, extras={self.extras!r})"


@dataclass(frozen=True, slots=True)
class GeneratedVariant:
    type_id: str
    branch: str
    value: Any


@dataclass(frozen=True, slots=True)
class RunCompleted:
    result: Any
    network: _network.NetworkState


@dataclass(frozen=True, slots=True)
class RunPending:
    execution: _execution.Execution
    instruction: _execution.NetworkInstruction


RunProgress: TypeAlias = RunCompleted | RunPending


@dataclass(frozen=True, slots=True)
class StartExecution:
    failure: _execution.RunFailure


def _payload(shape: Mapping[str, Any]) -> Any:
    if "value" in shape:
        return shape["value"]
    return shape.get("fields")


def _integer_encoding_form(profile: Mapping[str, Any], domain: str | None) -> str:
    target = domain if domain is not None else profile.get("default_integer_domain")
    for binding in profile.get("integer_domains", ()):
        if binding.get("name") == target:
            forms = [form.get("tag") for form in binding.get("forms", ())]
            if "Number" in forms:
                return "number"
            if "IntegralDecimal" in forms:
                return "decimal"
            if "DecimalString" in forms:
                return "string"
    return "number"


class GeneratedRuntime:
    def __init__(
        self,
        checked: CheckedSignatureGeneration,
        manifest: MaterializationManifest,
        materialized_scope_digest: str,
        type_names: Mapping[str, str],
        symbol_values: Mapping[str, str] | None = None,
    ) -> None:
        if not isinstance(checked, CheckedSignatureGeneration):
            raise TypeError("CheckedSignatureGeneration required")
        self._checked = checked
        self._ctx = checked.values
        self._library: dict[str, Any] = checked.input["signatures"]
        self._profile: dict[str, Any] = self._library["profile"]
        self._manifest = manifest
        self._scope_digest = materialized_scope_digest
        self._type_names = dict(type_names)
        self._symbol_values = dict(symbol_values or {})
        self._nodes: dict[str, dict[str, Any]] = {
            node["id"]: node["shape"] for node in self._library["nodes"]
        }
        self._definitions: dict[str, dict[str, Any]] = {
            defn["id"]: defn for defn in self._library["definitions"]
        }
        self._mat_types: frozenset[str] = frozenset(manifest.types)
        self._mat_public_types: frozenset[str] = frozenset(manifest.public_types)
        self._mat_definitions: frozenset[str] = frozenset(manifest.definitions)
        self._mat_entrypoints: frozenset[str] = frozenset(manifest.entrypoints)
        self._product_meta: dict[str, tuple[tuple[tuple[str, str, str, bool, bool], ...], str | None, str | None]] = {}
        self._sealed_meta: dict[
            str,
            tuple[str, str, tuple[tuple[str, str, bool, str, str | None], ...], bool],
        ] = {}
        self._index_shapes()

        self._codecs: dict[str, tuple[Callable[[Any], Any], Callable[[Any], Any]]] = {}
        for type_id in self._type_names:
            self._codecs[type_id] = (self._make_decoder(type_id), self._make_encoder(type_id))
        self._declarations: dict[str, Any] = {}
        self._entrypoints: dict[str, Any] = {}
        self._entrypoint_shapes: dict[str, tuple[str, str]] = {}
        op_shapes: dict[str, tuple[str, str]] = {}
        for defn in self._library["definitions"]:
            def_id = defn["id"]
            if def_id not in self._mat_definitions:
                continue
            shape = defn["shape"]
            tag = shape["tag"]
            if tag in ("Value", "Message"):
                target = _payload(shape)
                if target in self._codecs:
                    self._declarations[def_id] = self._codecs[target][0]
            elif tag == "Symbol":
                self._declarations[def_id] = _payload(shape)
            elif tag == "Operation":
                self._declarations[def_id] = lambda arguments, binding, did=def_id: self.prepare_operation(
                    did, binding, arguments
                )
                op_ident = "".join(ch if (ch.isascii() and (ch.isalnum() or ch == "_")) else "_" for ch in def_id)
                if not op_ident or not (op_ident[0].isascii() and (op_ident[0].isalpha() or op_ident[0] == "_")):
                    op_ident = f"value_{op_ident}"
                if op_ident in _PYTHON_KEYWORDS:
                    op_ident = f"{op_ident}_field"
                op_digest = hashlib.sha256(def_id.encode("utf-8")).hexdigest()[:12]
                op_name = f"D_{op_ident}_{op_digest}"
                op_shapes[def_id] = (f"{op_name}Input", f"{op_name}Outcome")
        for entry in checked.input["entrypoints"]:
            entry_id = entry["identity"]
            if entry_id not in self._mat_entrypoints:
                continue
            def_id = entry["definition"]
            if def_id in self._declarations:
                self._entrypoints[entry_id] = self._declarations[def_id]
            if def_id in op_shapes:
                self._entrypoint_shapes[entry_id] = op_shapes[def_id]
        composition_doc = checked.input.get("composition")
        if isinstance(composition_doc, dict) and isinstance(composition_doc.get("problem"), dict):
            problem_id = composition_doc["problem"].get("identity")
            if isinstance(problem_id, str):
                self._entrypoint_shapes[problem_id] = ("Arguments", "Result")

    def _make_decoder(self, tid: str) -> Callable[[Any], Any]:
        def _dec(raw: Any) -> Any:
            return self.decode(tid, raw)

        return _dec

    def _make_encoder(self, tid: str) -> Callable[[Any], Any]:
        def _enc(value: Any) -> Any:
            return self.encode(tid, value)

        return _enc

    def _index_shapes(self) -> None:
        tag_model = self._profile.get("tag")
        tag_key: str | None = tag_model["key"] if isinstance(tag_model, dict) else None
        sealed_forms: dict[str, dict[str, Any]] = {}
        if isinstance(tag_model, dict):
            for form in tag_model.get("sealed", ()):
                sealed_forms[form["tag"]] = form
        for node_id, shape in self._nodes.items():
            kind = shape["tag"]
            spec = _payload(shape)
            if kind == "Product":
                raw_fields = spec["fields"]
                mapped = python_field_attributes([f["wire_name"] for f in raw_fields])
                fields_spec = tuple(
                    (
                        wire,
                        attr,
                        raw_fields[i]["slot"]["type_id"],
                        bool(raw_fields[i]["slot"]["required"]),
                        bool(raw_fields[i]["slot"]["nullable"]),
                    )
                    for i, (wire, attr) in enumerate(mapped)
                )
                extras = spec["extras"]
                extra_target = (
                    _payload(extras)["value"]["type_id"] if extras["tag"] == "Allow" else None
                )
                self._product_meta[node_id] = (fields_spec, extra_target, tag_key)
            elif kind == "Sealed":
                form_tag = spec["tag"]
                form = sealed_forms.get(form_tag)
                if form is not None and tag_key is not None:
                    raw_fields = form["fields"]
                    refinements = {r["key"]: r["leaf"] for r in spec.get("refinements", ())}
                    mapped = python_field_attributes([f["key"] for f in raw_fields])
                    sealed_fields_list: list[tuple[str, str, bool, str, str | None]] = []
                    for i, (wire, attr) in enumerate(mapped):
                        leaf = refinements.get(wire, raw_fields[i]["leaf"])
                        leaf_tag = leaf["tag"]
                        leaf_spec = _payload(leaf)
                        leaf_param = (
                            leaf_spec.get("wrapper")
                            if leaf_tag == "String"
                            else leaf_spec.get("domain")
                        )
                        sealed_fields_list.append(
                            (wire, attr, bool(raw_fields[i]["required"]), leaf_tag, leaf_param)
                        )
                    allow_extras = form["extras"]["tag"] == "Any"
                    self._sealed_meta[node_id] = (
                        tag_key,
                        form_tag,
                        tuple(sealed_fields_list),
                        allow_extras,
                    )

    @property
    def checked(self) -> CheckedSignatureGeneration:
        return self._checked

    @property
    def CODECS(self) -> dict[str, tuple[Callable[[Any], Any], Callable[[Any], Any]]]:
        return dict(self._codecs)

    @property
    def annotations(self) -> tuple[dict[str, Any], ...]:
        return tuple(self._library["annotations"])

    @property
    def groups(self) -> tuple[dict[str, Any], ...]:
        return tuple(self._library["groups"])

    @property
    def codecs(self) -> dict[str, tuple[Callable[[Any], Any], Callable[[Any], Any]]]:
        return dict(self._codecs)

    @property
    def declarations(self) -> dict[str, Any]:
        return dict(self._declarations)

    @property
    def entrypoints(self) -> dict[str, Any]:
        return dict(self._entrypoints)

    @property
    def entrypoint_shapes(self) -> dict[str, Any]:
        return dict(self._entrypoint_shapes)

    def _resolve_alias(self, type_id: str) -> str:
        seen: set[str] = set()
        current = type_id
        while current not in seen:
            seen.add(current)
            shape = self._nodes.get(current)
            if shape is None or shape["tag"] != "Alias":
                return current
            current = _payload(shape)["target"]
        return current

    def _build_value(self, type_id: str, raw: Any) -> Any:
        resolved = self._resolve_alias(type_id)
        shape = self._nodes[resolved]
        kind = shape["tag"]
        spec = _payload(shape)
        if kind == "Product":
            fields_spec, extra_target, tag_key = self._product_meta[resolved]
            out_fields: dict[str, Any] = {}
            known: set[str] = set()
            for wire, attr, child_id, _req, _nul in fields_spec:
                known.add(wire)
                if wire in raw:
                    val = raw[wire]
                    out_fields[attr] = None if val is None else self._build_value(child_id, val)
                else:
                    out_fields[attr] = None
            extras_list: list[tuple[str, Any]] = []
            if extra_target is not None:
                for k, v in raw.items():
                    if k in known:
                        continue
                    if tag_key is not None and k == tag_key:
                        extras_list.append((k, v))
                    else:
                        extras_list.append((k, None if v is None else self._build_value(extra_target, v)))
            return GeneratedRecord(resolved, out_fields, extras=extras_list, order=tuple(raw.keys()))
        if kind == "Sealed":
            tag_key, _form_tag, sealed_fields, allow_extras = self._sealed_meta[resolved]
            out_fields = {}
            known = {tag_key}
            for wire, attr, _req, leaf_tag, leaf_param in sealed_fields:
                known.add(wire)
                if wire not in raw:
                    out_fields[attr] = None
                else:
                    val = raw[wire]
                    if leaf_tag == "String":
                        out_fields[attr] = (
                            val
                            if leaf_param is None
                            else wrapDecode(self._ctx.profile, leaf_param, val)
                        )
                    else:
                        iv = _values.integer_value_for_domain(self._ctx.profile, leaf_param, val)
                        if iv is None:
                            raise ValueFailure(
                                resolved, (), _values.INTEGER_DOMAIN, PresentValue(val)
                            )
                        out_fields[attr] = iv
            extras_list = []
            if allow_extras:
                for k, v in raw.items():
                    if k not in known:
                        extras_list.append((k, v))
            return GeneratedRecord(resolved, out_fields, extras=extras_list, order=tuple(raw.keys()))
        if kind == "TaggedUnion":
            branches = spec["branches"]
            if not branches:
                raise ValueFailure(resolved, (), NO_BRANCH_SELECTED, PresentValue(raw))
            selected = select_union_branch(self._ctx.profile, branches, raw)
            if selected is None:
                raise ValueFailure(resolved, (), NO_BRANCH_SELECTED, PresentValue(raw))
            return GeneratedVariant(
                type_id=resolved,
                branch=selected["wire_tag"],
                value=self._build_value(selected["target"], raw),
            )
        if kind == "Integer":
            domain = spec.get("domain")
            val = _values.integer_value_for_domain(self._ctx.profile, domain, raw)
            if val is None:
                raise ValueFailure(resolved, (), _values.INTEGER_DOMAIN, PresentValue(raw))
            return val
        if kind == "Array":
            child_id = spec["item"]["type_id"]
            return [None if item is None else self._build_value(child_id, item) for item in raw]
        if kind == "String":
            wrapper = spec.get("wrapper")
            return raw if wrapper is None else wrapDecode(self._ctx.profile, wrapper, raw)
        if kind in ("Bytes", "RawBody"):
            policy = self._profile.get("bytes_policy") or {}
            wrapper = policy.get("wrapper")
            text = raw if wrapper is None else wrapDecode(self._ctx.profile, wrapper, raw)
            return base64.b64decode(text.replace("-", "+").replace("_", "/") + "=" * ((-len(text)) % 4))
        if kind == "Never":
            raise ValueFailure(resolved, (), NO_BRANCH_SELECTED, PresentValue(raw))
        return raw

    def _encode_value(self, type_id: str, value: Any) -> Any:
        resolved = self._resolve_alias(type_id)
        shape = self._nodes[resolved]
        kind = shape["tag"]
        spec = _payload(shape)
        if kind == "Product":
            if not isinstance(value, GeneratedRecord):
                raise ValueFailure(resolved, (), _values.wrong_value_kind("object"), PresentValue(value))
            fields_spec, extra_target, tag_key = self._product_meta[resolved]
            encoded_map: dict[str, Any] = {}
            present_set = set(value.order)
            for wire, attr, child_id, req, _nul in fields_spec:
                slot = getattr(value, attr)
                if req or slot is not None or wire in present_set:
                    encoded_map[wire] = None if slot is None else self._encode_value(child_id, slot)
            if extra_target is not None:
                for k, v in value.extras:
                    if tag_key is not None and k == tag_key:
                        encoded_map[k] = v
                    else:
                        encoded_map[k] = None if v is None else self._encode_value(extra_target, v)
            if not value.order:
                return encoded_map
            ordered_out: dict[str, Any] = {}
            for k in value.order:
                if k in encoded_map:
                    ordered_out[k] = encoded_map[k]
            for k, v in encoded_map.items():
                if k not in ordered_out:
                    ordered_out[k] = v
            return ordered_out
        if kind == "Sealed":
            if not isinstance(value, GeneratedRecord):
                raise ValueFailure(resolved, (), _values.wrong_value_kind("object"), PresentValue(value))
            tag_key, form_tag, sealed_fields, allow_extras = self._sealed_meta[resolved]
            encoded_map = {}
            present_set = set(value.order)
            for wire, attr, req, leaf_tag, leaf_param in sealed_fields:
                slot = getattr(value, attr)
                if req or slot is not None or wire in present_set:
                    if leaf_tag == "String":
                        encoded_map[wire] = (
                            slot
                            if leaf_param is None
                            else wrapEncode(self._ctx.profile, leaf_param, slot)
                        )
                    else:
                        if type(slot) is not int:
                            raise ValueFailure(
                                resolved, (), _values.wrong_value_kind("number"), PresentValue(slot)
                            )
                        form = _integer_encoding_form(self._profile, leaf_param)
                        if form == "number":
                            encoded_map[wire] = slot
                        elif form == "decimal":
                            encoded_map[wire] = _values.DecimalLiteral(_values.integer_digits(slot) + ".0")
                        else:
                            encoded_map[wire] = _values.integer_digits(slot)
            if allow_extras:
                for k, v in value.extras:
                    encoded_map[k] = v
            return withMember(tag_key, form_tag, encoded_map)
        if kind == "TaggedUnion":
            if not isinstance(value, GeneratedVariant):
                raise ValueFailure(resolved, (), NO_BRANCH_SELECTED, PresentValue(value))
            branches = spec["branches"]
            matched = next((b for b in branches if b["wire_tag"] == value.branch), None)
            if matched is None:
                raise ValueFailure(resolved, (), NO_BRANCH_SELECTED, PresentValue(value))
            encoded = self._encode_value(matched["target"], value.value)
            if matched["selector"]["tag"] == "InternalTag":
                tag_model = self._profile.get("tag")
                if isinstance(tag_model, dict):
                    return withMember(tag_model["key"], matched["wire_tag"], encoded)
            return encoded
        if kind == "Integer":
            if type(value) is not int:
                raise ValueFailure(resolved, (), _values.wrong_value_kind("number"), PresentValue(value))
            form = _integer_encoding_form(self._profile, spec.get("domain"))
            if form == "number":
                return value
            if form == "decimal":
                return _values.DecimalLiteral(_values.integer_digits(value) + ".0")
            return _values.integer_digits(value)
        if kind == "Array":
            child_id = spec["item"]["type_id"]
            if not isinstance(value, (list, tuple)):
                raise ValueFailure(resolved, (), _values.wrong_value_kind("array"), PresentValue(value))
            return [None if item is None else self._encode_value(child_id, item) for item in value]
        if kind == "String":
            wrapper = spec.get("wrapper")
            return value if wrapper is None else wrapEncode(self._ctx.profile, wrapper, value)
        if kind in ("Bytes", "RawBody"):
            if not isinstance(value, (bytes, bytearray)):
                raise ValueFailure(resolved, (), _values.wrong_value_kind("string"), PresentValue(value))
            policy = self._profile.get("bytes_policy") or {}
            wrapper = policy.get("wrapper")
            urlsafe = (policy.get("alphabet") or {}).get("tag") == "UrlSafe"
            text = (base64.urlsafe_b64encode(value) if urlsafe else base64.b64encode(value)).decode("ascii")
            return text if wrapper is None else wrapEncode(self._ctx.profile, wrapper, text)
        if kind == "Never":
            raise ValueFailure(resolved, (), NO_BRANCH_SELECTED, PresentValue(value))
        return value

    def decode(self, type_id: str, raw: Any) -> Any:
        exact = _values.exact_from_json(raw)
        self._ctx.validate(type_id, exact)
        return self._build_value(type_id, exact)

    def decode_exact(self, type_id: str, raw: Any) -> Any:
        self._ctx.validate(type_id, raw)
        return self._build_value(type_id, raw)

    def encode(self, type_id: str, value: Any) -> Any:
        encoded = self._encode_value(type_id, value)
        self._ctx.validate(type_id, encoded)
        return encoded

    def decode_with_defaults(self, type_id: str, text: str) -> Any:
        defaulted = self._ctx.decode_with_defaults(type_id, text)
        return self._build_value(type_id, defaulted.value)

    def validate_value(self, type_id: str, raw: Any) -> None:
        self._ctx.validate(type_id, raw)

    def codec(self, type_id: str) -> tuple[Callable[[Any], Any], Callable[[Any], Any]]:
        if type_id not in self._codecs:
            raise KeyError(type_id)
        return self._codecs[type_id]

    def record(self, type_id: str, /, **fields: Any) -> GeneratedRecord:
        resolved = self._resolve_alias(type_id)
        shape = self._nodes.get(resolved)
        if shape is None:
            raise KeyError(type_id)
        kind = shape["tag"]
        if kind == "Product":
            fields_spec, extra_target, _tag_key = self._product_meta[resolved]
            allowed_attrs = {attr for _, attr, _, _, _ in fields_spec}
            extras_val: Any = ()
            provided = dict(fields)
            if "extras" in provided:
                if extra_target is None:
                    raise TypeError(f"{type_id} does not allow extras")
                raw_extras = provided.pop("extras")
                extras_val = tuple(raw_extras.items()) if isinstance(raw_extras, Mapping) else tuple(raw_extras)
            unknown = set(provided) - allowed_attrs
            if unknown:
                raise TypeError(f"unknown field(s) for {type_id}: {sorted(unknown)}")
            rec_fields: dict[str, Any] = {}
            order: list[str] = []
            for wire, attr, _child_id, req, _nul in fields_spec:
                if attr in provided:
                    rec_fields[attr] = provided[attr]
                    order.append(wire)
                elif req:
                    raise TypeError(f"missing required field {attr!r} for {type_id}")
                else:
                    rec_fields[attr] = None
            for k, _ in extras_val:
                order.append(k)
            rec = GeneratedRecord(resolved, rec_fields, extras=extras_val, order=order)
            self.encode(type_id, rec)
            return rec
        if kind == "Sealed":
            _tag_key, _form_tag, sealed_fields, allow_extras = self._sealed_meta[resolved]
            allowed_attrs = {attr for _, attr, _, _, _ in sealed_fields}
            extras_val = ()
            provided = dict(fields)
            if "extras" in provided:
                if not allow_extras:
                    raise TypeError(f"{type_id} does not allow extras")
                raw_extras = provided.pop("extras")
                extras_val = tuple(raw_extras.items()) if isinstance(raw_extras, Mapping) else tuple(raw_extras)
            unknown = set(provided) - allowed_attrs
            if unknown:
                raise TypeError(f"unknown field(s) for {type_id}: {sorted(unknown)}")
            rec_fields = {}
            order = []
            for wire, attr, req, _lt, _lp in sealed_fields:
                if attr in provided:
                    rec_fields[attr] = provided[attr]
                    order.append(wire)
                elif req:
                    raise TypeError(f"missing required field {attr!r} for {type_id}")
                else:
                    rec_fields[attr] = None
            rec = GeneratedRecord(resolved, rec_fields, extras=extras_val, order=order)
            self.encode(type_id, rec)
            return rec
        raise TypeError(f"{type_id} is not a Product or Sealed type")

    def variant(self, type_id: str, branch: str, value: Any) -> GeneratedVariant:
        resolved = self._resolve_alias(type_id)
        shape = self._nodes.get(resolved)
        if shape is None or shape["tag"] != "TaggedUnion":
            raise TypeError(f"{type_id} is not a TaggedUnion type")
        var = GeneratedVariant(type_id=resolved, branch=branch, value=value)
        self.encode(type_id, var)
        return var

    def lookup_type(
        self, target_id: str
    ) -> MaterializationLookup[tuple[Callable[[Any], Any], Callable[[Any], Any]]]:
        if target_id in self._codecs:
            return Materialized(self._codecs[target_id])
        if target_id in self._nodes:
            return NotMaterialized(target_id, self._scope_digest)
        return UnknownTarget(target_id)

    def lookup_definition(self, target_id: str) -> MaterializationLookup[MaterializedDefinition]:
        defn = self._definitions.get(target_id)
        if defn is None:
            return UnknownTarget(target_id)
        if target_id in self._mat_definitions:
            kind: DefinitionKind = defn["shape"]["tag"]
            return Materialized(MaterializedDefinition(target_id, defn["wire_identity"], kind))
        return NotMaterialized(target_id, self._scope_digest)

    def examples(self, reference: str) -> tuple[Any, ...]:
        resolved = self._resolve_alias(reference)
        shape = self._nodes.get(resolved)
        if shape is None:
            raise KeyError(reference)
        if shape["tag"] == "String":
            return tuple(_payload(shape).get("examples", ()))
        return ()

    def prepare_operation(self, def_id: str, binding: Any, input_value: Any) -> Any:
        defn = self._definitions.get(def_id)
        if defn is None or defn["shape"]["tag"] != "Operation":
            raise KeyError(def_id)
        spec = _payload(defn["shape"])
        if spec["effect"]["tag"] != "HttpRequestResponse":
            raise TypeError(f"operation {def_id} is not HttpRequestResponse")
        if type(binding) is not _execution.NetworkBinding:
            raise TypeError("operations require NetworkBinding")
        result = binding.prepare(input_value)
        if isinstance(result, _execution.ExecutionFailure):
            return result
        if isinstance(result, _execution.ReadyCall):
            return result
        if not isinstance(result, _execution.CompletedCall):
            return _execution.InvalidPlan("provider preparation representation")
        outcome = result.result
        external_ids = {
            o["id"]
            for o in spec["outcomes"]
            if o["cause"]["tag"] == "ExternalCondition" and o["form"]["tag"] == "DeclaredFailure"
        }
        observed_id = binding.outcome_id(outcome)
        if observed_id not in external_ids:
            return _execution.InvalidPlan("undeclared external completion")
        return _execution.CompletedCall(outcome)


class GeneratedCompositionRuntime(GeneratedRuntime):
    def __init__(
        self,
        checked: CheckedSignatureGeneration,
        manifest: MaterializationManifest,
        materialized_scope_digest: str,
        type_names: Mapping[str, str],
        symbol_values: Mapping[str, str] | None = None,
    ) -> None:
        super().__init__(checked, manifest, materialized_scope_digest, type_names, symbol_values)
        if checked.admitted_composition is None or checked.composition is None:
            raise ValueError("CheckedSignatureGeneration has no admitted composition")
        self._admitted = checked.admitted_composition
        self._problem: dict[str, Any] = checked.composition["problem"]
        self._signatures: list[dict[str, Any]] = list(self._problem.get("signatures") or ())
        self._initial_args: list[dict[str, Any]] = [
            item
            for item in self._problem["initial_inputs"]
            if item.get("source", {}).get("tag") == "Argument"
        ]
        self._goal: dict[str, Any] = self._problem["goal"]

    def _decode_slot(self, value: Any, contract: Mapping[str, Any], value_failure: bool) -> Any:
        req = bool(contract["required"])
        nul = bool(contract["nullable"])
        tid = contract["type_id"]
        try:
            if isinstance(value, _composition.PresentValue):
                return self.decode_exact(tid, value.value)
        except ValueFailure as failure:
            return (
                _execution.ValueFailure(failure)
                if value_failure
                else _execution.InvalidPlan("provider input representation")
            )
        if isinstance(value, _composition.AbsentValue) and not req:
            return ABSENT
        if isinstance(value, _composition.NullValue) and nul:
            return None
        return _execution.InvalidPlan("provider input representation")

    def _encode_slot(
        self, value: Any, contract: Mapping[str, Any], condition: str, value_failure: bool
    ) -> Any:
        req = bool(contract["required"])
        nul = bool(contract["nullable"])
        tid = contract["type_id"]
        if isinstance(value, Absent):
            return _composition.ABSENT_VALUE if not req else _execution.InvalidPlan(condition)
        if value is None and nul:
            return _composition.NULL_VALUE
        try:
            return _composition.PresentValue(self.encode(tid, value))
        except ValueFailure as failure:
            return _execution.ValueFailure(failure) if value_failure else _execution.InvalidPlan(condition)

    def _build_port_record(
        self, type_id: str, port_defs: Sequence[Mapping[str, Any]], kwargs: Mapping[str, Any], outcome_id: str | None = None
    ) -> GeneratedRecord:
        mapped = python_field_attributes([p["id"] for p in port_defs])
        allowed = {attr for _, attr in mapped}
        unknown = set(kwargs) - allowed
        if unknown:
            raise TypeError(f"unknown port(s) for {type_id}: {sorted(unknown)}")
        fields: dict[str, Any] = {}
        for i, (_pid, attr) in enumerate(mapped):
            contract = port_defs[i]["contract"]
            if attr in kwargs:
                fields[attr] = kwargs[attr]
            elif not contract["required"]:
                fields[attr] = ABSENT
            else:
                raise TypeError(f"missing required port {attr!r} for {type_id}")
        return GeneratedRecord(type_id, fields, outcome_id=outcome_id)

    def arguments(self, /, **ports: Any) -> GeneratedRecord:
        return self._build_port_record("Arguments", self._initial_args, ports)

    def outcome(self, signature_index: int, outcome_id: str, /, **ports: Any) -> GeneratedRecord:
        sig = self._signatures[signature_index]
        matched = next((o for o in sig["outcomes"] if o["id"] == outcome_id), None)
        if matched is None:
            raise KeyError(f"unknown outcome {outcome_id!r} for signature {signature_index}")
        return self._build_port_record(
            f"Outcome{signature_index}:{outcome_id}",
            matched["value_ports"],
            ports,
            outcome_id=outcome_id,
        )

    def _provider_arguments(self, sig_index: int, ports: Any) -> Any:
        inputs = self._signatures[sig_index]["inputs"]
        mapped = python_field_attributes([p["id"] for p in inputs])
        fields: dict[str, Any] = {}
        for i, (pid, attr) in enumerate(mapped):
            raw = next((v for ident, v in ports if ident.value == pid), None)
            if raw is None:
                return _execution.InvalidPlan("missing provider input")
            decoded = self._decode_slot(raw, inputs[i]["contract"], False)
            if isinstance(decoded, _execution.ExecutionFailure):
                return decoded
            fields[attr] = decoded
        return GeneratedRecord(f"ProviderArguments{sig_index}", fields)

    def _provider_result(self, sig_index: int, result: Any) -> Any:
        outcome_id = getattr(result, "outcome_id", None)
        if not isinstance(outcome_id, str):
            return _execution.InvalidPlan("provider result representation")
        outcomes = self._signatures[sig_index]["outcomes"]
        matched = next((o for o in outcomes if o["id"] == outcome_id), None)
        if matched is None:
            return _execution.InvalidPlan("provider result representation")
        vports = matched["value_ports"]
        mapped = python_field_attributes([p["id"] for p in vports])
        encoded_ports: list[tuple[Any, Any]] = []
        for i, (pid, attr) in enumerate(mapped):
            if not hasattr(result, attr):
                return _execution.InvalidPlan("provider result representation")
            encoded = self._encode_slot(
                getattr(result, attr), vports[i]["contract"], "provider result representation", False
            )
            if isinstance(encoded, _execution.ExecutionFailure):
                return encoded
            encoded_ports.append((_composition.PortId(pid), encoded))
        return _execution.CallResult(_composition.OutcomeId(outcome_id), tuple(encoded_ports))

    def _provider_list(self, providers: Any) -> tuple[Any, ...]:
        prepared = self._admitted.prepared
        values: list[Any] = []
        for index, sig in enumerate(self._signatures):
            call_key = f"call{index}"
            provider_impl = (
                providers[call_key]
                if isinstance(providers, Mapping)
                else getattr(providers, call_key)
            )
            if sig["effect"]["tag"] == "HttpRequestResponse":
                external_ids = {
                    o["id"]
                    for o in sig["outcomes"]
                    if o["cause"]["tag"] == "ExternalCondition"
                    and o["form"]["tag"] == "DeclaredFailure"
                }

                def _prepare(ports: Any, idx: int = index, binding: Any = provider_impl, ext: set[str] = external_ids) -> Any:
                    args = self._provider_arguments(idx, ports)
                    if isinstance(args, _execution.ExecutionFailure):
                        return args
                    prep = binding.prepare(args)
                    if isinstance(prep, _execution.ExecutionFailure):
                        return prep
                    if isinstance(prep, _execution.ReadyCall):
                        return prep
                    if not isinstance(prep, _execution.CompletedCall):
                        return _execution.InvalidPlan("provider preparation representation")
                    out = prep.result
                    oid = getattr(out, "outcome_id", None)
                    if oid not in ext or binding.outcome_id(out) != oid:
                        return _execution.InvalidPlan("undeclared external completion")
                    res = self._provider_result(idx, out)
                    return res if isinstance(res, _execution.ExecutionFailure) else _execution.CompletedCall(res)

                def _decode(response: Any, idx: int = index, binding: Any = provider_impl) -> Any:
                    res = binding.transport.decode(response)
                    if isinstance(res, _execution.ExecutionFailure):
                        return res
                    return self._provider_result(idx, res)

                impl: Any = _execution.PreparedHttpProvider(
                    _execution.PreparedNetworkOwner(_prepare, _decode)
                )
            else:

                def _call(ports: Any, idx: int = index, cb: Any = provider_impl) -> Any:
                    args = self._provider_arguments(idx, ports)
                    if isinstance(args, _execution.ExecutionFailure):
                        return args
                    res = cb(args)
                    if isinstance(res, _execution.ExecutionFailure):
                        return res
                    return self._provider_result(idx, res)

                impl = _execution.PureProvider(_call)
            values.append(_execution.Provider(prepared.input.signatures[index].reference, impl))
        return tuple(values)

    def _decode_result(self, result: Any) -> Any:
        if isinstance(result, _execution.Success):
            outputs = self._goal["outputs"]
            mapped = python_field_attributes([o["id"] for o in outputs])
            fields: dict[str, Any] = {}
            for i, (oid, attr) in enumerate(mapped):
                raw = next((v for ident, v in result.outputs if ident.value == oid), None)
                if raw is None:
                    return _execution.InvalidPlan("goal output missing")
                decoded = self._decode_slot(raw, outputs[i]["contract"], True)
                if isinstance(decoded, _execution.ExecutionFailure):
                    return decoded
                fields[attr] = decoded
            return GeneratedRecord("ResultSuccess", fields)
        if isinstance(result, _execution.DeclaredFailure):
            failures = self._goal["failures"]
            for idx, fail in enumerate(failures):
                if result.embedding.value == fail["id"]:
                    decoded = self._decode_slot(result.value, fail["contract"], True)
                    if isinstance(decoded, _execution.ExecutionFailure):
                        return decoded
                    return GeneratedRecord(f"ResultFailure{idx}", {"value": decoded}, outcome_id=fail["id"])
            return _execution.InvalidPlan("failure output missing")
        return _execution.InvalidPlan("execution result representation")

    def _map_progress(self, progress: Any) -> Any:
        if isinstance(progress, _execution.RunFailure):
            return progress
        if isinstance(progress, _execution.Completed):
            decoded = self._decode_result(progress.result)
            if isinstance(decoded, _execution.ExecutionFailure):
                return _execution.RunFailure(decoded, progress.network)
            return RunCompleted(decoded, progress.network)
        if isinstance(progress, _execution.Pending):
            return RunPending(progress.execution, progress.instruction)
        return _execution.InvalidPlan("execution progress representation")

    def run(
        self,
        providers: Any,
        arguments: Any,
        network: _network.NetworkState,
    ) -> RunCompleted | RunPending | StartExecution:
        mapped = python_field_attributes([item["id"] for item in self._initial_args])
        encoded_args: list[tuple[Any, Any]] = []
        for i, (iid, attr) in enumerate(mapped):
            val = arguments[attr] if isinstance(arguments, Mapping) else getattr(arguments, attr)
            encoded = self._encode_slot(val, self._initial_args[i]["contract"], "argument representation", True)
            if isinstance(encoded, _execution.ExecutionFailure):
                return StartExecution(_execution.RunFailure(encoded, network))
            encoded_args.append((_composition.InputId(iid), encoded))
        progress = self._map_progress(
            _execution.start(
                self._admitted,
                self._provider_list(providers),
                tuple(encoded_args),
                network,
            )
        )
        if isinstance(progress, _execution.RunFailure):
            return StartExecution(progress)
        return progress  # type: ignore[no-any-return]

    def resume(
        self,
        execution: _execution.Execution,
        observation: _execution.ExecutionObservation,
    ) -> RunCompleted | RunPending | _execution.RunFailure:
        return self._map_progress(_execution.resume(execution, observation))  # type: ignore[no-any-return]
