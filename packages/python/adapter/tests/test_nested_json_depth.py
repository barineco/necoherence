# SPDX-FileCopyrightText: 2026 barineco
# SPDX-License-Identifier: MIT

import json
from typing import Literal

from hypothesis import given, settings, strategies as st
import pytest

from necoherence.signature_values import (
    DecimalLiteral,
    JsonFailure,
    ValueContext,
    _json_size,
    canonical_wire,
    decode_wire_json,
    encode_wire_json,
    exact_decode,
    exact_encode,
    exact_from_json,
    integer_from_digits,
    variant,
)
from necoherence.type_signatures import _graph

SHALLOW = 1000
DEEP = 10000


def nested_arrays(depth):
    return "[" * depth + "]" * depth


def nested_objects(depth):
    return '{"child":' * depth + "{}" + "}" * depth


def context(nodes):
    return ValueContext(_graph({"profile": {"tag": None}, "nodes": nodes, "definitions": []}))


def array_node():
    return {
        "id": "list",
        "shape": variant("Array", {"item": {"type_id": "list", "nullable": False}, "min_length": None, "max_length": None}),
    }


def child_node():
    return {
        "id": "node",
        "shape": variant(
            "Product",
            {
                "fields": [{"wire_name": "child", "slot": {"type_id": "node", "required": False, "nullable": False}}],
                "extras": variant("Reject"),
            },
        ),
    }


def unknown_node():
    return {"id": "any", "shape": variant("Unknown", variant("Any"))}


@pytest.mark.parametrize("depth", [SHALLOW, DEEP])
def test_nested_arrays_are_read_with_their_size(depth):
    assert _json_size(decode_wire_json(nested_arrays(depth))) == depth


@pytest.mark.parametrize("depth", [SHALLOW, DEEP])
def test_nested_objects_are_read_with_their_size(depth):
    assert _json_size(decode_wire_json(nested_objects(depth))) == depth + 1


@pytest.mark.parametrize("depth", [SHALLOW, DEEP])
def test_nested_arrays_are_converted_to_exact_values_with_their_size(depth):
    assert _json_size(exact_from_json(decode_wire_json(nested_arrays(depth)))) == depth


@pytest.mark.parametrize("depth", [SHALLOW, DEEP])
def test_nested_values_are_written_back_as_their_canonical_text(depth):
    assert canonical_wire(decode_wire_json(nested_arrays(depth))) == nested_arrays(depth)
    assert canonical_wire(decode_wire_json(nested_objects(depth))) == nested_objects(depth)
    assert encode_wire_json(decode_wire_json(nested_arrays(depth))) == nested_arrays(depth)


@pytest.mark.parametrize("depth", [SHALLOW, DEEP])
def test_nested_values_round_trip_through_exact_encoding(depth):
    for text in (nested_arrays(depth), nested_objects(depth)):
        value = exact_from_json(decode_wire_json(text))
        assert _json_size(exact_decode(exact_encode(value))) == _json_size(value)


@pytest.mark.parametrize("depth", [SHALLOW, DEEP])
def test_nested_arrays_are_accepted_by_a_recursive_array_type(depth):
    value = decode_wire_json(nested_arrays(depth))
    assert context([array_node()]).validate("list", value) is value
    assert context([array_node()]).encode("list", value) is value


@pytest.mark.parametrize("depth", [SHALLOW, DEEP])
def test_nested_objects_are_accepted_by_a_recursive_product_type(depth):
    value = decode_wire_json(nested_objects(depth))
    assert context([child_node()]).validate("node", value) is value


@pytest.mark.parametrize("depth", [SHALLOW, DEEP])
def test_nested_values_are_accepted_by_an_unknown_type(depth):
    for text in (nested_arrays(depth), nested_objects(depth)):
        value = decode_wire_json(text)
        assert context([unknown_node()]).validate("any", value) is value


@pytest.mark.parametrize("depth", [SHALLOW, DEEP])
def test_nested_arrays_keep_their_size_when_defaults_are_materialized(depth):
    result = context([array_node()]).decode_with_defaults("list", nested_arrays(depth))
    assert result.applications == ()
    assert _json_size(result.value) == depth


def test_mixed_deep_nesting_decodes_iteratively():
    text = '[{"a":' * 5000 + "1" + "}]" * 5000
    value = decode_wire_json(text)
    assert _json_size(value) == 10001


@pytest.mark.parametrize(
    "invalid_text",
    [
        "",
        "   ",
        "\t\r\n",
        "\f1",
        "\v1",
        "\ufeff1",
        '"a\nb"',
        '"\x00"',
        '"\x1f"',
        r'"\a"',
        r'"\x20"',
        r'"\u123"',
        r'"\u123g"',
        r'"\u"',
        '"abc',
        '"abc\\',
        r'"\ud800"',
        r'"\udc00"',
        r'"\ud800\u0041"',
        '"\ud800"',
        "1 2",
        "{} []",
        "true false",
        "truefalse",
        "NaN",
        "Infinity",
        "-Infinity",
        "01",
        "-01",
        "-",
        ".5",
        "+1",
        "1.",
        "1e",
        "1e+",
        "1e-",
        "1e10000",
        "[1,]",
        '{"a":1,}',
        "[}",
        "{1:2}",
        '{"a"}',
        '{"a":}',
        '{"a":1,"a":2}',
        "[" * DEEP,
        '{"a":' * DEEP,
    ],
)
def test_rfc8259_invalid_inputs_raise_json_failure(invalid_text: str) -> None:
    with pytest.raises(JsonFailure):
        decode_wire_json(invalid_text)


def _reference_decode(text: str) -> object:
    def pairs(rows: list[tuple[str, object]]) -> dict[str, object]:
        result: dict[str, object] = {}
        for key, value in rows:
            if key in result:
                raise JsonFailure(f"duplicate object key: {key}")
            result[key] = value
        return result

    def reject_constant(token: str) -> object:
        raise ValueError(token)

    return json.loads(
        text,
        object_pairs_hook=pairs,
        parse_int=integer_from_digits,
        parse_float=DecimalLiteral,
        parse_constant=reject_constant,
    )


def _same_value_and_type(left: object, right: object) -> bool:
    if type(left) is not type(right):
        return False
    if isinstance(left, list) and isinstance(right, list):
        return len(left) == len(right) and all(_same_value_and_type(a, b) for a, b in zip(left, right))
    if isinstance(left, dict) and isinstance(right, dict):
        return list(left.keys()) == list(right.keys()) and all(
            _same_value_and_type(left[k], right[k]) for k in left
        )
    return left == right


_SURROGATE_CATEGORIES: tuple[Literal["Cs"], ...] = ("Cs",)
_VALID_SCALARS = st.one_of(
    st.none(),
    st.booleans(),
    st.integers(min_value=-(10**25), max_value=10**25),
    st.floats(allow_nan=False, allow_infinity=False, min_value=-1e20, max_value=1e20),
    st.text(alphabet=st.characters(blacklist_categories=_SURROGATE_CATEGORIES), max_size=24),
)
_VALID_JSON = st.recursive(
    _VALID_SCALARS,
    lambda children: st.one_of(
        st.lists(children, max_size=6),
        st.dictionaries(
            st.text(alphabet=st.characters(blacklist_categories=_SURROGATE_CATEGORIES), max_size=12),
            children,
            max_size=6,
        ),
    ),
    max_leaves=20,
)


@settings(max_examples=120, deadline=None)
@given(data=_VALID_JSON, ensure_ascii=st.booleans())
def test_iterative_decoder_matches_reference_json_loads(data: object, ensure_ascii: bool) -> None:
    wire = json.dumps(data, ensure_ascii=ensure_ascii, allow_nan=False)
    actual = decode_wire_json(wire)
    expected = _reference_decode(wire)
    assert _same_value_and_type(actual, expected)


@pytest.mark.parametrize(
    "wire",
    [
        '"\\/"',
        '"\\u004A\\uD83D\\uDE00"',
        '\t\r\n{\n "a"\t:\r"\\/\\u004A\\uD83D\\uDE00",\r\n "b"\t:\n[\t-0,\r1E+2,\n0.0e-0\r]\n}\r\n',
        ' \t\r\n[\r\n ]\t ',
        ' \t\r\n{\r\n }\t ',
    ],
)
def test_iterative_decoder_matches_reference_on_non_default_rfc8259_syntax(wire: str) -> None:
    assert _same_value_and_type(decode_wire_json(wire), _reference_decode(wire))
