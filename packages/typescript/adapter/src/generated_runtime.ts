// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: MIT

import * as V from "./semantic_values.js";
import * as S from "./semantic_signatures.js";
import * as C from "./semantic_composition.js";
import * as E from "./semantic_execution.js";
import type * as N from "./network-effect.js";

export type Option<T> = { readonly tag: "None" } | { readonly tag: "Some"; readonly value: T };
export type Presence<T> =
  | { readonly tag: "Absent" }
  | { readonly tag: "Null" }
  | { readonly tag: "Present"; readonly value: T };

export interface CarrierCodec<T> {
  decode(value: V.ExactJson): T;
  decodeWithDefaults(text: string): T;
  encode(value: T): V.ExactJson;
}

export interface GeneratedRuntimeOptions {
  readonly manifest: S.MaterializationManifest;
  readonly materializedScopeDigest: string;
}

export interface GeneratedRuntimeHandle<TypeMap extends Record<string, unknown> = Record<string, unknown>> {
  readonly checked: S.CheckedSignatureGeneration;
  readonly signatureGraph: V.ValueGraph;
  readonly annotations: readonly S.Annotation[];
  annotationsFor(target: S.AnnotationTarget): readonly S.Annotation[];
  validateValue(targetId: string, value: V.ExactJson): V.ValidatedValue;
  lookupType(targetId: string): S.MaterializationLookup<S.SignatureCodec<V.ExactJson>>;
  codec<K extends keyof TypeMap & string>(typeId: K): CarrierCodec<TypeMap[K]>;
  decode<K extends keyof TypeMap & string>(typeId: K, value: V.ExactJson): TypeMap[K];
  decodeWithDefaults<K extends keyof TypeMap & string>(typeId: K, text: string): TypeMap[K];
  encode<K extends keyof TypeMap & string>(typeId: K, value: TypeMap[K]): V.ExactJson;
  operation(defId: string): S.OperationContract;
  prepareCall<A, B>(
    defId: string,
    binding: S.NetworkBinding<A, B>,
    input: A,
  ): E.Result<S.PrepareResult<N.AttemptInput, B>>;
  run(providers: Record<string, unknown>, args: Record<string, unknown>, network: N.NetworkState): GeneratedRunResult;
  resume(execution: E.Execution, observation: E.ExecutionObservation): GeneratedRunResult;
}

export type GeneratedRunProgress =
  | { readonly tag: "Completed"; readonly result: unknown; readonly network: N.NetworkState }
  | { readonly tag: "Pending"; readonly execution: E.Execution; readonly instruction: E.NetworkInstruction };

export type GeneratedRunResult =
  | { readonly tag: "Ok"; readonly value: GeneratedRunProgress }
  | { readonly tag: "Failed"; readonly failure: E.RunFailure };

type Decoded<T> = { readonly tag: "Ok"; readonly value: T } | { readonly tag: "Failed"; readonly condition: string };

function decoded<T>(value: T): Decoded<T> {
  return { tag: "Ok", value };
}

function undecodable(condition: string): Decoded<never> {
  return { tag: "Failed", condition };
}

function integerValue(context: V.ValueContext, value: V.ExactJson, domain: string | null): Decoded<bigint> {
  const integer = V.integerValueForDomain(context.prepared, domain, value);
  return integer === null ? undecodable("validated integer") : decoded(integer);
}

function integerExact(
  context: V.ValueContext,
  shape: Extract<V.TypeShape, { readonly tag: "Integer" }>,
  value: bigint,
): V.ExactJson {
  const domain = context.profile.integer_domains.find(
    candidate => candidate.name === (shape.value.domain ?? context.profile.default_integer_domain),
  );
  const forms = domain?.forms ?? [];
  if (forms.some(form => form.tag === "Number")) return { tag: "Integer", value: value.toString() };
  if (forms.some(form => form.tag === "IntegralDecimal")) return { tag: "Decimal", text: `${value.toString()}.0` };
  if (forms.some(form => form.tag === "DecimalString")) return { tag: "String", value: value.toString() };
  throw new V.SemanticEvidenceError("integer encoding form");
}

function decodeCarrier(context: V.ValueContext, reference: V.TypeRef, value: V.ExactJson): Decoded<unknown> {
  const shape = context.node(reference).shape;
  if (shape.tag === "Alias") return decodeCarrier(context, shape.fields.target, value);
  if (shape.tag === "Never" || shape.tag === "Opaque") return undecodable("uninhabited type");
  if (shape.tag === "Unit") return value.tag === "Null" ? decoded(null) : undecodable("validated unit");
  if (shape.tag === "Boolean") return value.tag === "Bool" ? decoded(value.value) : undecodable("validated boolean");
  if (shape.tag === "Integer") return integerValue(context, value, shape.value.domain);
  if (shape.tag === "Decimal") return value.tag === "Decimal" ? decoded(new V.DecimalValue(value.text)) : undecodable("validated decimal");
  if (shape.tag === "String") {
    return value.tag !== "String" && shape.value.wrapper === null
      ? undecodable("validated string")
      : decoded(
          shape.value.wrapper === null
            ? (value as Extract<V.ExactJson, { readonly tag: "String" }>).value
            : V.wrapDecode(context.prepared, shape.value.wrapper, value),
        );
  }
  if (shape.tag === "Bytes" || shape.tag === "RawBody") {
    const bytes = V.decodeBytes(context.prepared, value);
    return bytes === null ? undecodable("valid encoded bytes") : decoded(bytes);
  }
  if (shape.tag === "Unknown") return decoded(V.immutableDynamic(value));
  if (shape.tag === "Array") {
    if (value.tag !== "Array") return undecodable("validated array");
    const items: unknown[] = [];
    for (const item of value.items) {
      if (item.tag === "Null" && shape.value.item.nullable) {
        items.push(null);
        continue;
      }
      const child = decodeCarrier(context, shape.value.item.type_ref, item);
      if (child.tag === "Failed") return child;
      items.push(child.value);
    }
    return decoded(Object.freeze(items));
  }
  if (shape.tag === "Product") {
    if (value.tag !== "Object") return undecodable("validated product");
    const result: Record<string, unknown> = Object.create(null) as Record<string, unknown>;
    for (const field of shape.value.fields) {
      const item = V.memberValue(field.wire_name, value.members);
      if (item === undefined) continue;
      if (item.tag === "Null" && field.slot.nullable) {
        result[field.wire_name] = null;
        continue;
      }
      const child = decodeCarrier(context, field.slot.type_ref, item);
      if (child.tag === "Failed") return child;
      result[field.wire_name] = child.value;
    }
    if (shape.value.extras.tag === "Allow") {
      for (const item of value.members) {
        if (!shape.value.fields.some(field => field.wire_name === item.key) && item.key !== context.profile.tag?.key) {
          if (item.value.tag === "Null" && shape.value.extras.fields.value.nullable) {
            result[item.key] = null;
            continue;
          }
          const child = decodeCarrier(context, shape.value.extras.fields.value.type_ref, item.value);
          if (child.tag === "Failed") return child;
          result[item.key] = child.value;
        }
      }
    }
    const tagKey = context.profile.tag?.key;
    if (tagKey !== undefined && !Object.hasOwn(result, tagKey)) {
      const tagVal = V.memberValue(tagKey, value.members);
      if (tagVal !== undefined) result[tagKey] = V.immutableDynamic(tagVal);
    }
    return decoded(Object.freeze(V.preserveObjectOrder(result, value.members.map(item => item.key))));
  }
  if (shape.tag === "Sealed") {
    const form = context.profile.tag!.sealed.find(candidate => candidate.tag === shape.fields.tag)!;
    const result: Record<string, unknown> = Object.create(null) as Record<string, unknown>;
    for (const field of form.fields) {
      const item = value.tag === "Object" ? V.memberValue(field.key, value.members) : undefined;
      if (item === undefined) continue;
      const refinement = shape.fields.refinements.find(candidate => candidate.key === field.key)?.leaf ?? field.leaf;
      if (refinement.tag === "String") {
        if (refinement.value.wrapper === null && item.tag !== "String") return undecodable("validated string");
        result[field.key] =
          refinement.value.wrapper === null
            ? (item as Extract<V.ExactJson, { readonly tag: "String" }>).value
            : V.wrapDecode(context.prepared, refinement.value.wrapper, item);
      } else {
        const leaf = integerValue(context, item, refinement.value.domain);
        if (leaf.tag === "Failed") return leaf;
        result[field.key] = leaf.value;
      }
    }
    if (form.extras.tag === "Any" && value.tag === "Object") {
      for (const item of value.members) {
        if (item.key !== context.profile.tag!.key && !form.fields.some(field => field.key === item.key)) {
          result[item.key] = V.immutableDynamic(item.value);
        }
      }
    }
    return decoded(Object.freeze(result));
  }
  if (shape.tag === "TaggedUnion") {
    const branch = V.selectBranch(context, reference, value);
    if (branch === null) return undecodable("validated union discriminator");
    const child = decodeCarrier(context, branch.target, value);
    return child.tag === "Failed" ? child : decoded(Object.freeze({ branch: branch.wire_tag, value: child.value }));
  }
  return decoded(value);
}

function encodeCarrier(context: V.ValueContext, reference: V.TypeRef, carrier: unknown): V.ExactJson {
  const shape = context.node(reference).shape;
  if (shape.tag === "Alias") return encodeCarrier(context, shape.fields.target, carrier);
  if (shape.tag === "Never" || shape.tag === "Opaque") throw new V.SemanticEvidenceError("uninhabited carrier");
  if (shape.tag === "Unit") return { tag: "Null" };
  if (shape.tag === "Boolean") return { tag: "Bool", value: carrier as boolean };
  if (shape.tag === "Integer") return integerExact(context, shape, carrier as bigint);
  if (shape.tag === "Decimal") return { tag: "Decimal", text: String(carrier) };
  if (shape.tag === "String") {
    return shape.value.wrapper === null
      ? { tag: "String", value: carrier as string }
      : V.wrapEncode(context.profile, shape.value.wrapper, carrier as string);
  }
  if (shape.tag === "Bytes" || shape.tag === "RawBody") return V.bytesExact(carrier as Uint8Array, context.profile);
  if (shape.tag === "Unknown") return V.dynamicExact(carrier as V.DynamicValue);
  if (shape.tag === "Array") {
    return {
      tag: "Array",
      items: (carrier as readonly unknown[]).map(item =>
        item === null && shape.value.item.nullable ? { tag: "Null" } : encodeCarrier(context, shape.value.item.type_ref, item),
      ),
    };
  }
  if (shape.tag === "Product") {
    const record = carrier as Record<string, unknown>;
    const members: { key: string; value: V.ExactJson }[] = [];
    for (const field of shape.value.fields) {
      if (Object.hasOwn(record, field.wire_name) && record[field.wire_name] !== undefined) {
        members.push({
          key: field.wire_name,
          value:
            record[field.wire_name] === null && field.slot.nullable
              ? { tag: "Null" }
              : encodeCarrier(context, field.slot.type_ref, record[field.wire_name]),
        });
      }
    }
    if (shape.value.extras.tag === "Allow") {
      for (const key of Object.keys(record)) {
        if (
          record[key] !== undefined &&
          !shape.value.fields.some(field => field.wire_name === key) &&
          key !== context.profile.tag?.key
        ) {
          members.push({
            key,
            value:
              record[key] === null && shape.value.extras.fields.value.nullable
                ? { tag: "Null" }
                : encodeCarrier(context, shape.value.extras.fields.value.type_ref, record[key]),
          });
        }
      }
    }
    const tagKey = context.profile.tag?.key;
    if (
      tagKey !== undefined &&
      !members.some(item => item.key === tagKey) &&
      Object.hasOwn(record, tagKey) &&
      record[tagKey] !== undefined
    ) {
      members.push({ key: tagKey, value: V.dynamicExact(record[tagKey] as V.DynamicValue) });
    }
    return V.orderedObject(members, record);
  }
  if (shape.tag === "Sealed") {
    const record = carrier as Record<string, unknown>;
    const form = context.profile.tag!.sealed.find(candidate => candidate.tag === shape.fields.tag)!;
    const members: { key: string; value: V.ExactJson }[] = [];
    for (const field of form.fields) {
      if (Object.hasOwn(record, field.key) && record[field.key] !== undefined) {
        const refinement = shape.fields.refinements.find(candidate => candidate.key === field.key)?.leaf ?? field.leaf;
        const val =
          refinement.tag === "String"
            ? refinement.value.wrapper === null
              ? ({ tag: "String", value: record[field.key] as string } as const)
              : V.wrapEncode(context.profile, refinement.value.wrapper, record[field.key] as string)
            : integerExact(context, { tag: "Integer", value: refinement.value }, record[field.key] as bigint);
        members.push({ key: field.key, value: val });
      }
    }
    if (form.extras.tag === "Any") {
      for (const key of Object.keys(record)) {
        if (
          record[key] !== undefined &&
          key !== context.profile.tag!.key &&
          !form.fields.some(field => field.key === key)
        ) {
          members.push({ key, value: V.dynamicExact(record[key] as V.DynamicValue) });
        }
      }
    }
    return V.withMember(context.profile.tag!.key, shape.fields.tag, { tag: "Object", members });
  }
  if (shape.tag === "TaggedUnion") {
    const variant = carrier as { readonly branch: string; readonly value: unknown };
    const branch = shape.value.branches.find(candidate => candidate.wire_tag === variant.branch);
    if (branch === undefined) throw new V.SemanticEvidenceError("declared union branch");
    const encoded = encodeCarrier(context, branch.target, variant.value);
    return branch.selector.tag === "InternalTag" ? V.withMember(context.profile.tag!.key, branch.wire_tag, encoded) : encoded;
  }
  return carrier as V.ExactJson;
}

function decodeSlot(context: V.ValueContext, slot: V.SlotContract, value: V.ExactSlot): Decoded<unknown> {
  if (slot.required && !slot.nullable) {
    return value.tag === "Present" ? decodeCarrier(context, slot.type_ref, value.value) : undecodable("validated required field");
  }
  if (!slot.required && slot.nullable) {
    if (value.tag !== "Present") return decoded(value);
    const item = decodeCarrier(context, slot.type_ref, value.value);
    return item.tag === "Failed" ? item : decoded({ tag: "Present", value: item.value });
  }
  if (slot.required && slot.nullable) {
    if (value.tag === "Null") return decoded({ tag: "None" });
    if (value.tag !== "Present") return undecodable("validated required nullable field");
    const item = decodeCarrier(context, slot.type_ref, value.value);
    return item.tag === "Failed" ? item : decoded({ tag: "Some", value: item.value });
  }
  if (value.tag === "Absent") return decoded({ tag: "None" });
  if (value.tag !== "Present") return undecodable("validated nonnullable field");
  const item = decodeCarrier(context, slot.type_ref, value.value);
  return item.tag === "Failed" ? item : decoded({ tag: "Some", value: item.value });
}

function encodeSlot(context: V.ValueContext, slot: V.SlotContract, value: unknown): V.ExactSlot {
  if (slot.required && !slot.nullable) {
    return { tag: "Present", value: encodeCarrier(context, slot.type_ref, value) };
  }
  if (!slot.required && slot.nullable) {
    const p = value as Presence<unknown>;
    return p.tag === "Present" ? { tag: "Present", value: encodeCarrier(context, slot.type_ref, p.value) } : p;
  }
  const opt = value as Option<unknown>;
  if (opt.tag === "None") return slot.required ? { tag: "Null" } : { tag: "Absent" };
  return { tag: "Present", value: encodeCarrier(context, slot.type_ref, opt.value) };
}

function tupleValue(values: readonly unknown[]): unknown {
  if (values.length === 0) return undefined;
  if (values.length === 1) return values[0];
  return Object.freeze([...values]);
}

function isUninhabitedShape(context: V.ValueContext, reference: V.TypeRef, seen = new Set<string>()): boolean {
  const name = reference.definition_name;
  if (seen.has(name)) return false;
  seen.add(name);
  const shape = context.node(reference).shape;
  if (shape.tag === "Never" || shape.tag === "Opaque") return true;
  if (shape.tag === "Alias") return isUninhabitedShape(context, shape.fields.target, seen);
  if (shape.tag === "TaggedUnion" && shape.value.branches.length === 0) return true;
  return false;
}

export function createGeneratedRuntime<TypeMap extends Record<string, unknown> = Record<string, unknown>>(
  checked: S.CheckedSignatureGeneration,
  options: GeneratedRuntimeOptions,
): GeneratedRuntimeHandle<TypeMap> {
  S.requireCheckedLibrary(checked.signatures);
  const context = checked.signatures.context;
  const library = checked.signatures.library;
  const refs = checked.signatures.refs;
  const materializedPublic = new Set(options.manifest.public_types);
  const signatureCodecCache = new Map<string, S.SignatureCodec<V.ExactJson>>();
  const carrierCodecCache = new Map<string, CarrierCodec<unknown>>();

  const validatedJson = (reference: V.TypeRef, value: V.ExactJson): V.ExactJson => {
    V.validated(V.validateValue(context, reference, value), reference);
    return value;
  };

  const carrierValue = <T>(reference: V.TypeRef, value: V.ExactJson): T => {
    const result = decodeCarrier(context, reference, value);
    if (result.tag === "Failed") throw new V.SemanticEvidenceError(result.condition);
    return result.value as T;
  };

  const getCarrierCodec = (typeId: string): CarrierCodec<unknown> => {
    const existing = carrierCodecCache.get(typeId);
    if (existing !== undefined) return existing;
    const reference = refs.get(typeId);
    if (reference === undefined || !materializedPublic.has(typeId)) {
      throw new V.SemanticEvidenceError(`unmaterialized or unknown type: ${typeId}`);
    }
    const built: CarrierCodec<unknown> = isUninhabitedShape(context, reference)
      ? Object.freeze({
          decode(value: V.ExactJson): never {
            throw new V.SemanticValueError(
              V.valueFailure(reference, [], { tag: "Uninhabited" }, { tag: "Present", value }, []),
            );
          },
          decodeWithDefaults(text: string): never {
            const value = V.parseExact(text);
            context.decodeWithDefaults(reference, text);
            throw new V.SemanticValueError(
              V.valueFailure(reference, [], { tag: "Uninhabited" }, { tag: "Present", value }, []),
            );
          },
          encode(value: never): V.ExactJson {
            return value;
          },
        })
      : Object.freeze({
          decode(value: V.ExactJson): unknown {
            return carrierValue(reference, validatedJson(reference, value));
          },
          decodeWithDefaults(text: string): unknown {
            return carrierValue(reference, context.decodeWithDefaults(reference, text).value);
          },
          encode(value: unknown): V.ExactJson {
            return validatedJson(reference, encodeCarrier(context, reference, value));
          },
        });
    carrierCodecCache.set(typeId, built);
    return built;
  };

  const operationsById = new Map<string, S.OperationContract>();
  for (const def of library.definitions) {
    if (def.shape.tag === "Operation") {
      operationsById.set(def.id, def.shape.value);
    }
  }

  const mapProgress = (
    admitted: E.AdmittedComposition,
    progress: E.RunResult,
  ): GeneratedRunResult => {
    if (progress.tag === "Failed") return progress;
    if (progress.value.tag === "Pending") {
      return { tag: "Ok", value: progress.value };
    }
    const goal = admitted.prepared.input.goal;
    const res = progress.value.result;
    if (res.tag === "Success") {
      const vals: unknown[] = [];
      for (const out of goal.outputs) {
        const found = res.outputs.find(([id]) => id === out.id)?.[1];
        if (found === undefined) {
          return {
            tag: "Failed",
            failure: { cause: { tag: "InvalidPlan", condition: "goal output missing" }, network: progress.value.network },
          };
        }
        const dec = decodeSlot(context, out.contract, found);
        if (dec.tag === "Failed") {
          return {
            tag: "Failed",
            failure: {
              cause: { tag: "Value", failure: { tag: "CertificateMismatch", condition: dec.condition } },
              network: progress.value.network,
            },
          };
        }
        vals.push(dec.value);
      }
      return {
        tag: "Ok",
        value: {
          tag: "Completed",
          result: { tag: "Success", values: tupleValue(vals) },
          network: progress.value.network,
        },
      };
    }
    for (let i = 0; i < goal.failures.length; i += 1) {
      const fail = goal.failures[i]!;
      if (res.embedding === fail.id) {
        const dec = decodeSlot(context, fail.contract, res.value);
        if (dec.tag === "Failed") {
          return {
            tag: "Failed",
            failure: {
              cause: { tag: "Value", failure: { tag: "CertificateMismatch", condition: dec.condition } },
              network: progress.value.network,
            },
          };
        }
        return {
          tag: "Ok",
          value: {
            tag: "Completed",
            result: { tag: `Failure${i}`, value: dec.value },
            network: progress.value.network,
          },
        };
      }
    }
    return {
      tag: "Failed",
      failure: { cause: { tag: "InvalidPlan", condition: "failure output missing" }, network: progress.value.network },
    };
  };

  const handle: GeneratedRuntimeHandle<TypeMap> = {
    checked,
    signatureGraph: context.graph,
    annotations: library.annotations,
    annotationsFor(target: S.AnnotationTarget): readonly S.Annotation[] {
      return library.annotations.filter(entry => V.same(entry.target, target));
    },
    validateValue(targetId: string, value: V.ExactJson): V.ValidatedValue {
      const ref = refs.get(targetId);
      if (ref === undefined) {
        throw new V.SemanticEvidenceError(`unknown type target: ${targetId}`);
      }
      return V.validated(V.validateValue(context, ref, value), ref);
    },
    lookupType(targetId: string): S.MaterializationLookup<S.SignatureCodec<V.ExactJson>> {
      if (materializedPublic.has(targetId) && refs.has(targetId)) {
        let sc = signatureCodecCache.get(targetId);
        if (sc === undefined) {
          sc = checked.codec(targetId);
          signatureCodecCache.set(targetId, sc);
        }
        return { tag: "Materialized", value: sc };
      }
      if (refs.has(targetId)) {
        return { tag: "NotMaterialized", target_ref: targetId, materialized_scope_digest: options.materializedScopeDigest };
      }
      return { tag: "UnknownTarget", target_ref: targetId };
    },
    codec<K extends keyof TypeMap & string>(typeId: K): CarrierCodec<TypeMap[K]> {
      return getCarrierCodec(typeId) as CarrierCodec<TypeMap[K]>;
    },
    decode<K extends keyof TypeMap & string>(typeId: K, value: V.ExactJson): TypeMap[K] {
      return getCarrierCodec(typeId).decode(value) as TypeMap[K];
    },
    decodeWithDefaults<K extends keyof TypeMap & string>(typeId: K, text: string): TypeMap[K] {
      return getCarrierCodec(typeId).decodeWithDefaults(text) as TypeMap[K];
    },
    encode<K extends keyof TypeMap & string>(typeId: K, value: TypeMap[K]): V.ExactJson {
      return getCarrierCodec(typeId).encode(value);
    },
    operation(defId: string): S.OperationContract {
      const op = operationsById.get(defId);
      if (op === undefined) throw new V.SemanticEvidenceError(`unknown operation: ${defId}`);
      return op;
    },
    prepareCall<A, B>(
      defId: string,
      binding: S.NetworkBinding<A, B>,
      input: A,
    ): E.Result<S.PrepareResult<N.AttemptInput, B>> {
      const op = operationsById.get(defId);
      if (op === undefined) throw new V.SemanticEvidenceError(`unknown operation: ${defId}`);
      return S.prepareCall(op, binding, input);
    },
    run(providers: Record<string, unknown>, args: Record<string, unknown>, network: N.NetworkState): GeneratedRunResult {
      const admitted = checked.composition;
      if (admitted === null) {
        return {
          tag: "Failed",
          failure: { cause: { tag: "InvalidPlan", condition: "no admitted composition" }, network },
        };
      }
      const problem = admitted.prepared.input;
      const rawProblem = (checked.input.composition as { readonly problem: { readonly signatures: readonly { readonly form: { readonly tag: string; readonly value: string | { readonly name: string } }; readonly outcomes: readonly S.SignatureOutcome[] }[] } } | null)?.problem;
      const providerList: E.Provider[] = problem.signatures.map((sig, index): E.Provider => {
        const provider = providers[`call${index}`];
        const decodeArgs = (ports: readonly (readonly [C.PortId, V.ExactSlot])[]): E.Result<unknown> => {
          const vals: unknown[] = [];
          for (const port of sig.inputs) {
            const found = ports.find(([id]) => id === port.id)?.[1];
            if (found === undefined) {
              return { tag: "Failed", failure: { tag: "InvalidPlan", condition: "missing provider input" } };
            }
            const dec = decodeSlot(context, port.contract, found);
            if (dec.tag === "Failed") {
              return { tag: "Failed", failure: { tag: "InvalidPlan", condition: "provider input representation" } };
            }
            vals.push(dec.value);
          }
          return { tag: "Ok", value: tupleValue(vals) };
        };
        const encodeOutcome = (outcome: { readonly tag: string; readonly values: readonly unknown[] }): E.CallResult => {
          const arm = Number(outcome.tag.slice(1));
          const contract = sig.outcomes[arm]!;
          return {
            outcome: contract.id,
            outputs: contract.valuePorts.map((port, pIdx) => [port.id, encodeSlot(context, port.contract, outcome.values[pIdx])] as const),
          };
        };
        if (sig.effect.tag === "HttpRequestResponse") {
          const binding = provider as S.NetworkBinding<unknown, { readonly tag: string; readonly values: readonly unknown[] }>;
          const rawSig = rawProblem?.signatures[index];
          const formVal = rawSig?.form.value;
          const opId = typeof formVal === "string" ? formVal : formVal?.name;
          const opContract = opId !== undefined ? operationsById.get(opId) : undefined;
          const opOutcomes = opContract?.outcomes ?? rawSig?.outcomes ?? [];
          return {
            reference: sig.reference,
            implementation: {
              tag: "PreparedHttp",
              owner: {
                prepare(ports) {
                  const decodedArgs = decodeArgs(ports);
                  if (decodedArgs.tag === "Failed") return decodedArgs;
                  const prep = S.prepareCall({ outcomes: opOutcomes }, binding, decodedArgs.value);
                  if (prep.tag === "Failed") return prep;
                  if (prep.value.tag === "Ready") return { tag: "Ok", value: { tag: "Ready", input: prep.value.value } };
                  return { tag: "Ok", value: { tag: "Completed", result: encodeOutcome(prep.value.value.value) } };
                },
                decode(response) {
                  const dec = binding.transport.decode(response);
                  return dec.tag === "Failed" ? dec : { tag: "Ok", value: encodeOutcome(dec.value) };
                },
              },
            },
          };
        }
        const fn = provider as (arg: unknown) => E.Result<{ readonly tag: string; readonly values: readonly unknown[] }>;
        return {
          reference: sig.reference,
          implementation: {
            tag: "Pure",
            callback(ports) {
              const decodedArgs = decodeArgs(ports);
              if (decodedArgs.tag === "Failed") return decodedArgs;
              const out = fn(decodedArgs.value);
              return out.tag === "Failed" ? out : { tag: "Ok", value: encodeOutcome(out.value) };
            },
          },
        };
      });
      const initialArgs = problem.initialInputs.filter(item => item.source.tag === "Argument");
      const encodedArgs: (readonly [C.InputId, V.ExactSlot])[] = initialArgs.map((item, idx) => [
        item.id,
        encodeSlot(context, item.contract, args[`argument${idx}`]),
      ]);
      return mapProgress(admitted, E.start(admitted, providerList, encodedArgs, network));
    },
    resume(execution: E.Execution, observation: E.ExecutionObservation): GeneratedRunResult {
      const admitted = checked.composition;
      const progress = E.resume(execution, observation);
      if (admitted === null) {
        if (progress.tag === "Failed") return progress;
        const net = progress.value.tag === "Completed" ? progress.value.network : execution.network;
        return {
          tag: "Failed",
          failure: {
            cause: { tag: "InvalidPlan", condition: "no admitted composition" },
            network: net,
          },
        };
      }
      return mapProgress(admitted, progress);
    },
  };
  return Object.freeze(handle);
}
