-- SPDX-FileCopyrightText: 2026 barineco
-- SPDX-License-Identifier: AGPL-3.0-only

import NecoQuotient.Observation
import NecoQuotient.Congruence
import Necoherence.SemanticCodec
import Necoherence.SemanticValidation

namespace NecoherenceTools.StructuralQuotient

open NecoQuotient
open Necoherence.ExactJson Necoherence.SemanticTypes Necoherence.SemanticValidation Necoherence.SemanticCodec

inductive SealedLeafSkeleton where
  | string (wrapper : Option String)
  | integer (domain : Option String)
  deriving BEq, DecidableEq, Repr

inductive QuotientSkeleton where
  | boolean
  | integer (domain : Option String)
  | decimal
  | string (wrapper : Option String)
  | bytes
  | unit
  | unknown
  | never
  | sealed (tag : String) (refinements : List (String × SealedLeafSkeleton))
  | array (nullable : Bool) (item : QuotientSkeleton)
  | product (fields : List (Bool × Bool × QuotientSkeleton)) (extras : Option (Bool × QuotientSkeleton))
  | taggedUnion (branches : List (Bool × QuotientSkeleton))
  | truncated
  deriving BEq, Repr

inductive WireNodeMeta where
  | leaf
  | array (item : WireNodeMeta)
  | product (fields : List (String × WireNodeMeta)) (extras : Option WireNodeMeta)
  | taggedUnion (branches : List (String × BranchSelector × WireNodeMeta))
  deriving BEq, Repr

inductive CodecSlot (α : Type) where
  | absent
  | null
  | present (value : α)
  deriving Repr

inductive CodecValue where
  | bool (value : Bool)
  | int (value : Int)
  | dec (text : String)
  | str (value : String)
  | bytes (value : Bytes)
  | unit
  | raw (value : JsonValue)
  | array (items : List (Option CodecValue))
  | product (fields : List (CodecSlot CodecValue)) (extras : List (String × Option CodecValue))
  | branch (index : Nat) (payload : CodecValue)
  deriving Repr

def sealedLeafSkeleton : SealedLeaf → SealedLeafSkeleton
  | .string spec => .string spec.wrapper
  | .integer spec => .integer spec.domain

private def insertSortedRefinement (entry : String × SealedLeafSkeleton) :
    List (String × SealedLeafSkeleton) → List (String × SealedLeafSkeleton)
  | [] => [entry]
  | head :: tail =>
    if entry.1 ≤ head.1 then entry :: head :: tail
    else head :: insertSortedRefinement entry tail

def normalizeRefinements (refinements : List SealedRefinement) : List (String × SealedLeafSkeleton) :=
  refinements.foldl (fun acc r => insertSortedRefinement (r.key, sealedLeafSkeleton r.leaf) acc) []

def lookupNode (graph : SemanticGraph) (ref : TypeRef) : Option TypeNode :=
  graph.nodes.find? (fun node => node.ref == ref)

def skeletonOfShape (graph : SemanticGraph) : Nat → TypeShape → QuotientSkeleton
  | _, .boolean _ => .boolean
  | _, .integer spec => .integer spec.domain
  | _, .decimal _ => .decimal
  | _, .string spec => .string spec.wrapper
  | _, .bytes _ => .bytes
  | _, .rawBody _ => .bytes
  | _, .unit => .unit
  | _, .unknown _ => .unknown
  | _, .never => .never
  | _, .opaque _ => .never
  | _, .sealed tag refinements => .sealed tag (normalizeRefinements refinements)
  | 0, .alias _ _ => .truncated
  | fuel + 1, .alias target _ =>
    match lookupNode graph target with
    | none => .unknown
    | some node => skeletonOfShape graph fuel node.shape
  | 0, .array _ => .truncated
  | fuel + 1, .array spec =>
    let itemSkel := match lookupNode graph spec.item.typeRef with
      | none => .unknown
      | some node => skeletonOfShape graph fuel node.shape
    .array spec.item.nullable itemSkel
  | 0, .product _ => .truncated
  | fuel + 1, .product spec =>
    let fieldSkels := spec.fields.map fun field =>
      let childSkel := match lookupNode graph field.slot.typeRef with
        | none => .unknown
        | some node => skeletonOfShape graph fuel node.shape
      (field.slot.required, field.slot.nullable, childSkel)
    let extraSkel := match spec.extras with
      | .reject => none
      | .allow _ elem =>
        let childSkel := match lookupNode graph elem.typeRef with
          | none => .unknown
          | some node => skeletonOfShape graph fuel node.shape
        some (elem.nullable, childSkel)
    .product fieldSkels extraSkel
  | 0, .taggedUnion _ => .truncated
  | fuel + 1, .taggedUnion spec =>
    let branchSkels := spec.branches.map fun branch =>
      let childSkel := match lookupNode graph branch.target with
        | none => .unknown
        | some node => skeletonOfShape graph fuel node.shape
      (branch.selector == .internalTag, childSkel)
    .taggedUnion branchSkels

def skeletonOfRef (graph : SemanticGraph) (fuel : Nat) (ref : TypeRef) : QuotientSkeleton :=
  match lookupNode graph ref with
  | none => .unknown
  | some node => skeletonOfShape graph fuel node.shape

def skeletonOf (graph : SemanticGraph) (fuel : Nat) (node : TypeNode) : QuotientSkeleton :=
  skeletonOfShape graph fuel node.shape

def wireMetaOfShape (graph : SemanticGraph) : Nat → TypeShape → WireNodeMeta
  | 0, .alias _ _ => .leaf
  | fuel + 1, .alias target _ =>
    match lookupNode graph target with
    | none => .leaf
    | some node => wireMetaOfShape graph fuel node.shape
  | 0, .array _ => .leaf
  | fuel + 1, .array spec =>
    let itemMeta := match lookupNode graph spec.item.typeRef with
      | none => .leaf
      | some node => wireMetaOfShape graph fuel node.shape
    .array itemMeta
  | 0, .product _ => .leaf
  | fuel + 1, .product spec =>
    let fieldMetas := spec.fields.map fun field =>
      let childMeta := match lookupNode graph field.slot.typeRef with
        | none => .leaf
        | some node => wireMetaOfShape graph fuel node.shape
      (field.wireName, childMeta)
    let extraMeta := match spec.extras with
      | .reject => none
      | .allow _ elem =>
        let childMeta := match lookupNode graph elem.typeRef with
          | none => .leaf
          | some node => wireMetaOfShape graph fuel node.shape
        some childMeta
    .product fieldMetas extraMeta
  | 0, .taggedUnion _ => .leaf
  | fuel + 1, .taggedUnion spec =>
    let branchMetas := spec.branches.map fun branch =>
      let childMeta := match lookupNode graph branch.target with
        | none => .leaf
        | some node => wireMetaOfShape graph fuel node.shape
      (branch.wireTag, branch.selector, childMeta)
    .taggedUnion branchMetas
  | _, _ => .leaf

def wireMetaOfRef (graph : SemanticGraph) (fuel : Nat) (ref : TypeRef) : WireNodeMeta :=
  match lookupNode graph ref with
  | none => .leaf
  | some node => wireMetaOfShape graph fuel node.shape

def wireMetaOf (graph : SemanticGraph) (fuel : Nat) (node : TypeNode) : WireNodeMeta :=
  wireMetaOfShape graph fuel node.shape

def encodeIntegerForDomain (profile : VersionedSemanticProfile) (domain : Option String) (value : Int) :
    Except ValidationFailure JsonValue :=
  match integerBinding profile domain with
  | none => invariantFailure "integer encoding"
  | some binding =>
    if binding.forms.contains .number then pure (.num value)
    else if binding.forms.contains .integralDecimal then pure (.dec (toString value ++ ".0"))
    else if binding.forms.contains .decimalString then pure (.str (toString value))
    else invariantFailure "integer encoding"

def decodeIntegerForDomain (profile : VersionedSemanticProfile) (domain : Option String) (value : JsonValue) :
    Except ValidationFailure Int :=
  match integerValueForDomain profile domain value with
  | some n => pure n
  | none => invariantFailure "validated integer"

def encodeStringWithWrapper (profile : VersionedSemanticProfile) (wrapper : Option String) (value : String) :
    Except ValidationFailure JsonValue :=
  match wrapper with
  | none => pure (.str value)
  | some name =>
    match profile.wrappers.find? (fun w => w.name == name) with
    | some w => pure (wrapEncode w value)
    | none => invariantFailure "string wrapper"

def decodeStringWithWrapper (profile : VersionedSemanticProfile) (wrapper : Option String) (value : JsonValue) :
    Except ValidationFailure String :=
  match wrapper with
  | none =>
    match value with
    | .str s => pure s
    | _ => invariantFailure "validated string"
  | some name =>
    match profile.wrappers.find? (fun w => w.name == name) with
    | some w => wrapDecode w value
    | none => invariantFailure "string wrapper"

def encodeSealedWithTag (profile : VersionedSemanticProfile) (tag : String) (value : JsonValue) :
    Except ValidationFailure JsonValue :=
  match profile.tag with
  | some model => pure (withMember model.key (.str tag) value)
  | none => invariantFailure "tag model"

private def dummySourceRef : SourceRef :=
  { repository := "", revision := "", path := "", contentDigest := "", documentId := "" }

def selectorMatchesRaw (profile : VersionedSemanticProfile) (wireTag : String)
    (selector : BranchSelector) (value : JsonValue) : Bool :=
  let dummyBranch : UnionBranch := {
    target := { source := dummySourceRef, definitionName := "", pointer := [] }
    wireTag := wireTag
    selector := selector
    origin := { source := dummySourceRef, pointer := [] }
  }
  selectorMatches profile dummyBranch value

def selectBranchMeta (profile : VersionedSemanticProfile)
    (branches : List (String × BranchSelector × WireNodeMeta)) (value : JsonValue) :
    Option (Nat × String × BranchSelector × WireNodeMeta) :=
  let rec go (idx : Nat) : List (String × BranchSelector × WireNodeMeta) →
      Option (Nat × String × BranchSelector × WireNodeMeta)
    | [] => none
    | (wt, sel, childMeta) :: rest =>
      if selectorMatchesRaw profile wt sel value then some (idx, wt, sel, childMeta)
      else go (idx + 1) rest
  go 0 branches

def packArrayItemsWith (nullable : Bool) (packItem : CodecValue → Except ValidationFailure JsonValue) :
    List (Option CodecValue) → Except ValidationFailure (List JsonValue)
  | [] => pure []
  | none :: rest => do
    if nullable then
      let tail ← packArrayItemsWith nullable packItem rest
      pure (.null :: tail)
    else invariantFailure "nonnullable array element"
  | some item :: rest => do
    let head ← packItem item
    let tail ← packArrayItemsWith nullable packItem rest
    pure (head :: tail)

def packExtraEntriesWith (nullable : Bool) (packElem : CodecValue → Except ValidationFailure JsonValue) :
    List (String × Option CodecValue) → Except ValidationFailure (List (String × JsonValue))
  | [] => pure []
  | (k, none) :: rest => do
    if nullable then
      let tail ← packExtraEntriesWith nullable packElem rest
      pure ((k, .null) :: tail)
    else invariantFailure "nonnullable extra"
  | (k, some v) :: rest => do
    let head ← packElem v
    let tail ← packExtraEntriesWith nullable packElem rest
    pure ((k, head) :: tail)

def unpackArrayItemsWith (nullable : Bool) (unpackItem : JsonValue → Except ValidationFailure CodecValue) :
    List JsonValue → Except ValidationFailure (List (Option CodecValue))
  | [] => pure []
  | .null :: rest => do
    if nullable then
      let tail ← unpackArrayItemsWith nullable unpackItem rest
      pure (none :: tail)
    else
      let head ← unpackItem .null
      let tail ← unpackArrayItemsWith nullable unpackItem rest
      pure (some head :: tail)
  | item :: rest => do
    let head ← unpackItem item
    let tail ← unpackArrayItemsWith nullable unpackItem rest
    pure (some head :: tail)

def unpackExtraEntriesWith (nullable : Bool) (unpackElem : JsonValue → Except ValidationFailure CodecValue) :
    List (String × JsonValue) → Except ValidationFailure (List (String × Option CodecValue))
  | [] => pure []
  | (k, .null) :: rest => do
    if nullable then
      let tail ← unpackExtraEntriesWith nullable unpackElem rest
      pure ((k, none) :: tail)
    else
      let head ← unpackElem .null
      let tail ← unpackExtraEntriesWith nullable unpackElem rest
      pure ((k, some head) :: tail)
  | (k, v) :: rest => do
    let head ← unpackElem v
    let tail ← unpackExtraEntriesWith nullable unpackElem rest
    pure ((k, some head) :: tail)

def packBySkeleton (profile : VersionedSemanticProfile) :
    QuotientSkeleton → WireNodeMeta → CodecValue → Except ValidationFailure JsonValue
  | .boolean, _, .bool b => pure (.bool b)
  | .boolean, _, _ => invariantFailure "boolean codec value"
  | .integer domain, _, .int n => encodeIntegerForDomain profile domain n
  | .integer _, _, _ => invariantFailure "integer codec value"
  | .decimal, _, .dec t => pure (.dec t)
  | .decimal, _, _ => invariantFailure "decimal codec value"
  | .string wrapper, _, .str s => encodeStringWithWrapper profile wrapper s
  | .string _, _, _ => invariantFailure "string codec value"
  | .bytes, _, .bytes b => pure (bytesEncode profile b)
  | .bytes, _, _ => invariantFailure "bytes codec value"
  | .unit, _, .unit => pure .null
  | .unit, _, _ => invariantFailure "unit codec value"
  | .unknown, _, .raw j => pure j
  | .unknown, _, _ => invariantFailure "unknown codec value"
  | .never, _, _ => invariantFailure "uninhabited"
  | .truncated, _, _ => invariantFailure "truncated"
  | .sealed tag _, _, .raw j => encodeSealedWithTag profile tag j
  | .sealed _ _, _, _ => invariantFailure "sealed codec value"
  | .array nullable itemSkel, .array itemMeta, .array items => do
    let encoded ← packArrayItemsWith nullable (packBySkeleton profile itemSkel itemMeta) items
    pure (.arr encoded)
  | .array _ _, _, _ => invariantFailure "array codec value"
  | .product fieldSkels extraSkel, .product fieldMetas extraMeta, .product slots extras => do
    let encodedFields ← packFields fieldSkels fieldMetas slots
    let encodedExtras ← match extraSkel, extraMeta with
      | none, _ =>
        match extras with
        | [] => pure []
        | _ :: _ => invariantFailure "unexpected extras"
      | some (nul, eSkel), some eMeta =>
        packExtraEntriesWith nul (packBySkeleton profile eSkel eMeta) extras
      | some _, none => invariantFailure "missing extra metadata"
    pure (.obj (encodedFields ++ encodedExtras))
  | .product _ _, _, _ => invariantFailure "product codec value"
  | .taggedUnion branchSkels, .taggedUnion branchMetas, .branch idx payload =>
    packBranch branchSkels branchMetas idx payload
  | .taggedUnion _, _, _ => invariantFailure "union codec value"
where
  packFields : List (Bool × Bool × QuotientSkeleton) → List (String × WireNodeMeta) →
      List (CodecSlot CodecValue) → Except ValidationFailure (List (String × JsonValue))
    | [], [], [] => pure []
    | (req, nul, skel) :: sRest, (wireName, fMeta) :: mRest, slot :: vRest => do
      let head ← match slot with
        | .absent => if req then invariantFailure "missing required field" else pure []
        | .null => if nul then pure [(wireName, .null)] else invariantFailure "null not allowed"
        | .present v => do
          let encoded ← packBySkeleton profile skel fMeta v
          pure [(wireName, encoded)]
      let tail ← packFields sRest mRest vRest
      pure (head ++ tail)
    | _, _, _ => invariantFailure "product arity mismatch"
  packBranch : List (Bool × QuotientSkeleton) → List (String × BranchSelector × WireNodeMeta) →
      Nat → CodecValue → Except ValidationFailure JsonValue
    | (isInternal, bSkel) :: _, (wireTag, _, bMeta) :: _, 0, payload => do
      let encoded ← packBySkeleton profile bSkel bMeta payload
      if isInternal then
        match profile.tag with
        | some model => pure (withMember model.key (.str wireTag) encoded)
        | none => invariantFailure "tag model"
      else pure encoded
    | _ :: sRest, _ :: mRest, idx + 1, payload => packBranch sRest mRest idx payload
    | _, _, _, _ => invariantFailure "invalid union branch index"

def unpackBySkeleton (profile : VersionedSemanticProfile) :
    QuotientSkeleton → WireNodeMeta → JsonValue → Except ValidationFailure CodecValue
  | .boolean, _, .bool b => pure (.bool b)
  | .boolean, _, _ => invariantFailure "validated boolean"
  | .integer domain, _, raw => do
    let n ← decodeIntegerForDomain profile domain raw
    pure (.int n)
  | .decimal, _, .dec t => pure (.dec t)
  | .decimal, _, _ => invariantFailure "validated decimal"
  | .string wrapper, _, raw => do
    let s ← decodeStringWithWrapper profile wrapper raw
    pure (.str s)
  | .bytes, _, raw => do
    let b ← bytesDecode profile raw
    pure (.bytes b)
  | .unit, _, .null => pure .unit
  | .unit, _, _ => invariantFailure "validated unit"
  | .unknown, _, raw => pure (.raw raw)
  | .never, _, _ => invariantFailure "uninhabited"
  | .truncated, _, _ => invariantFailure "truncated"
  | .sealed _ _, _, raw => pure (.raw raw)
  | .array nullable itemSkel, .array itemMeta, .arr items => do
    let decoded ← unpackArrayItemsWith nullable (unpackBySkeleton profile itemSkel itemMeta) items
    pure (.array decoded)
  | .array _ _, _, _ => invariantFailure "validated array"
  | .product fieldSkels extraSkel, .product fieldMetas extraMeta, .obj members => do
    let decodedFields ← unpackFields fieldSkels fieldMetas members
    let knownKeys := fieldMetas.map Prod.fst
    let unknownMembers := members.filter (fun pair => !knownKeys.contains pair.1)
    let decodedExtras ← match extraSkel, extraMeta with
      | none, _ => pure []
      | some (nul, eSkel), some eMeta =>
        unpackExtraEntriesWith nul (unpackBySkeleton profile eSkel eMeta) unknownMembers
      | some _, none => invariantFailure "missing extra metadata"
    pure (.product decodedFields decodedExtras)
  | .product _ _, _, _ => invariantFailure "validated product"
  | .taggedUnion branchSkels, .taggedUnion branchMetas, raw =>
    match selectBranchMeta profile branchMetas raw with
    | none => invariantFailure "validated union branch"
    | some (idx, _, _, _) => unpackBranch branchSkels branchMetas idx raw
  | .taggedUnion _, _, _ => invariantFailure "union metadata mismatch"
where
  unpackFields : List (Bool × Bool × QuotientSkeleton) → List (String × WireNodeMeta) →
      List (String × JsonValue) → Except ValidationFailure (List (CodecSlot CodecValue))
    | [], [], _ => pure []
    | (req, nul, skel) :: sRest, (wireName, fMeta) :: mRest, members => do
      let head ← match fieldValue members wireName with
        | .absent => if req then invariantFailure "missing required field" else pure .absent
        | .null => if nul then pure .null else invariantFailure "null not allowed"
        | .present raw => do
          let decoded ← unpackBySkeleton profile skel fMeta raw
          pure (.present decoded)
      let tail ← unpackFields sRest mRest members
      pure (head :: tail)
    | _, _, _ => invariantFailure "product arity mismatch"
  unpackBranch : List (Bool × QuotientSkeleton) → List (String × BranchSelector × WireNodeMeta) →
      Nat → JsonValue → Except ValidationFailure CodecValue
    | (_, bSkel) :: _, (_, _, bMeta) :: _, 0, raw => do
      let payload ← unpackBySkeleton profile bSkel bMeta raw
      pure (.branch 0 payload)
    | _ :: sRest, _ :: mRest, idx + 1, raw =>
      match unpackBranch sRest mRest idx raw with
      | .ok (.branch k payload) => pure (.branch (k + 1) payload)
      | .ok _ => invariantFailure "union branch tag"
      | .error err => .error err
    | _, _, _, _ => invariantFailure "invalid union branch index"

def directPackFieldsWith (packRef : TypeRef → CodecValue → Except ValidationFailure JsonValue) :
    List FieldSpec → List (CodecSlot CodecValue) → Except ValidationFailure (List (String × JsonValue))
  | [], [] => pure []
  | field :: fRest, slot :: vRest => do
    let head ← match slot with
      | .absent => if field.slot.required then invariantFailure "missing required field" else pure []
      | .null => if field.slot.nullable then pure [(field.wireName, .null)] else invariantFailure "null not allowed"
      | .present v => do
        let encoded ← packRef field.slot.typeRef v
        pure [(field.wireName, encoded)]
    let tail ← directPackFieldsWith packRef fRest vRest
    pure (head ++ tail)
  | _, _ => invariantFailure "product arity mismatch"

def directPackBranchWith (profile : VersionedSemanticProfile)
    (packRef : TypeRef → CodecValue → Except ValidationFailure JsonValue) :
    List UnionBranch → Nat → CodecValue → Except ValidationFailure JsonValue
  | branch :: _, 0, payload => do
    let encoded ← packRef branch.target payload
    if branch.selector == .internalTag then
      match profile.tag with
      | some model => pure (withMember model.key (.str branch.wireTag) encoded)
      | none => invariantFailure "tag model"
    else pure encoded
  | _ :: rest, idx + 1, payload => directPackBranchWith profile packRef rest idx payload
  | [], _, _ => invariantFailure "invalid union branch index"

def directPackShape (graph : SemanticGraph) :
    Nat → TypeShape → CodecValue → Except ValidationFailure JsonValue
  | _, .boolean _, .bool b => pure (.bool b)
  | _, .boolean _, _ => invariantFailure "boolean codec value"
  | _, .integer spec, .int n => encodeIntegerForDomain graph.profile spec.domain n
  | _, .integer _, _ => invariantFailure "integer codec value"
  | _, .decimal _, .dec t => pure (.dec t)
  | _, .decimal _, _ => invariantFailure "decimal codec value"
  | _, .string spec, .str s => encodeStringWithWrapper graph.profile spec.wrapper s
  | _, .string _, _ => invariantFailure "string codec value"
  | _, .bytes _, .bytes b => pure (bytesEncode graph.profile b)
  | _, .bytes _, _ => invariantFailure "bytes codec value"
  | _, .rawBody _, .bytes b => pure (bytesEncode graph.profile b)
  | _, .rawBody _, _ => invariantFailure "bytes codec value"
  | _, .unit, .unit => pure .null
  | _, .unit, _ => invariantFailure "unit codec value"
  | _, .unknown _, .raw j => pure j
  | _, .unknown _, _ => invariantFailure "unknown codec value"
  | _, .never, _ => invariantFailure "uninhabited"
  | _, .opaque _, _ => invariantFailure "uninhabited"
  | _, .sealed tag _, .raw j => encodeSealedWithTag graph.profile tag j
  | _, .sealed _ _, _ => invariantFailure "sealed codec value"
  | 0, .alias _ _, _ => invariantFailure "truncated"
  | fuel + 1, .alias target _, val =>
    match lookupNode graph target with
    | none => match val with | .raw j => pure j | _ => invariantFailure "unknown codec value"
    | some node => directPackShape graph fuel node.shape val
  | 0, .array _, _ => invariantFailure "truncated"
  | fuel + 1, .array spec, .array items => do
    let packRef := fun ref v => match lookupNode graph ref with
      | none => match v with | .raw j => pure j | _ => invariantFailure "unknown codec value"
      | some node => directPackShape graph fuel node.shape v
    let encoded ← packArrayItemsWith spec.item.nullable (packRef spec.item.typeRef) items
    pure (.arr encoded)
  | _ + 1, .array _, _ => invariantFailure "array codec value"
  | 0, .product _, _ => invariantFailure "truncated"
  | fuel + 1, .product spec, .product slots extras => do
    let packRef := fun ref v => match lookupNode graph ref with
      | none => match v with | .raw j => pure j | _ => invariantFailure "unknown codec value"
      | some node => directPackShape graph fuel node.shape v
    let encodedFields ← directPackFieldsWith packRef spec.fields slots
    let encodedExtras ← match spec.extras with
      | .reject =>
        match extras with
        | [] => pure []
        | _ :: _ => invariantFailure "unexpected extras"
      | .allow _ elem => packExtraEntriesWith elem.nullable (packRef elem.typeRef) extras
    pure (.obj (encodedFields ++ encodedExtras))
  | _ + 1, .product _, _ => invariantFailure "product codec value"
  | 0, .taggedUnion _, _ => invariantFailure "truncated"
  | fuel + 1, .taggedUnion spec, .branch idx payload =>
    let packRef := fun ref v => match lookupNode graph ref with
      | none => match v with | .raw j => pure j | _ => invariantFailure "unknown codec value"
      | some node => directPackShape graph fuel node.shape v
    directPackBranchWith graph.profile packRef spec.branches idx payload
  | _ + 1, .taggedUnion _, _ => invariantFailure "union codec value"

def directPack (graph : SemanticGraph) (fuel : Nat) (node : TypeNode) (val : CodecValue) :
    Except ValidationFailure JsonValue :=
  directPackShape graph fuel node.shape val

def directUnpackFieldsWith (unpackRef : TypeRef → JsonValue → Except ValidationFailure CodecValue) :
    List FieldSpec → List (String × JsonValue) → Except ValidationFailure (List (CodecSlot CodecValue))
  | [], _ => pure []
  | field :: fRest, members => do
    let head ← match fieldValue members field.wireName with
      | .absent => if field.slot.required then invariantFailure "missing required field" else pure .absent
      | .null => if field.slot.nullable then pure .null else invariantFailure "null not allowed"
      | .present raw => do
        let decoded ← unpackRef field.slot.typeRef raw
        pure (.present decoded)
    let tail ← directUnpackFieldsWith unpackRef fRest members
    pure (head :: tail)

def directUnpackBranchWith (unpackRef : TypeRef → JsonValue → Except ValidationFailure CodecValue) :
    List UnionBranch → Nat → JsonValue → Except ValidationFailure CodecValue
  | branch :: _, 0, raw => do
    let payload ← unpackRef branch.target raw
    pure (.branch 0 payload)
  | _ :: rest, idx + 1, raw =>
    match directUnpackBranchWith unpackRef rest idx raw with
    | .ok (.branch k payload) => pure (.branch (k + 1) payload)
    | .ok _ => invariantFailure "union branch tag"
    | .error err => .error err
  | [], _, _ => invariantFailure "invalid union branch index"

def directUnpackShape (graph : SemanticGraph) :
    Nat → TypeShape → JsonValue → Except ValidationFailure CodecValue
  | _, .boolean _, .bool b => pure (.bool b)
  | _, .boolean _, _ => invariantFailure "validated boolean"
  | _, .integer spec, raw => do
    let n ← decodeIntegerForDomain graph.profile spec.domain raw
    pure (.int n)
  | _, .decimal _, .dec t => pure (.dec t)
  | _, .decimal _, _ => invariantFailure "validated decimal"
  | _, .string spec, raw => do
    let s ← decodeStringWithWrapper graph.profile spec.wrapper raw
    pure (.str s)
  | _, .bytes _, raw => do
    let b ← bytesDecode graph.profile raw
    pure (.bytes b)
  | _, .rawBody _, raw => do
    let b ← bytesDecode graph.profile raw
    pure (.bytes b)
  | _, .unit, .null => pure .unit
  | _, .unit, _ => invariantFailure "validated unit"
  | _, .unknown _, raw => pure (.raw raw)
  | _, .never, _ => invariantFailure "uninhabited"
  | _, .opaque _, _ => invariantFailure "uninhabited"
  | _, .sealed _ _, raw => pure (.raw raw)
  | 0, .alias _ _, _ => invariantFailure "truncated"
  | fuel + 1, .alias target _, raw =>
    match lookupNode graph target with
    | none => pure (.raw raw)
    | some node => directUnpackShape graph fuel node.shape raw
  | 0, .array _, _ => invariantFailure "truncated"
  | fuel + 1, .array spec, .arr items => do
    let unpackRef := fun ref r => match lookupNode graph ref with
      | none => pure (.raw r)
      | some node => directUnpackShape graph fuel node.shape r
    let decoded ← unpackArrayItemsWith spec.item.nullable (unpackRef spec.item.typeRef) items
    pure (.array decoded)
  | _ + 1, .array _, _ => invariantFailure "validated array"
  | 0, .product _, _ => invariantFailure "truncated"
  | fuel + 1, .product spec, .obj members => do
    let unpackRef := fun ref r => match lookupNode graph ref with
      | none => pure (.raw r)
      | some node => directUnpackShape graph fuel node.shape r
    let decodedFields ← directUnpackFieldsWith unpackRef spec.fields members
    let knownKeys := spec.fields.map (fun field => field.wireName)
    let unknownMembers := members.filter (fun pair => !knownKeys.contains pair.1)
    let decodedExtras ← match spec.extras with
      | .reject => pure []
      | .allow _ elem => unpackExtraEntriesWith elem.nullable (unpackRef elem.typeRef) unknownMembers
    pure (.product decodedFields decodedExtras)
  | _ + 1, .product _, _ => invariantFailure "validated product"
  | 0, .taggedUnion _, _ => invariantFailure "truncated"
  | fuel + 1, .taggedUnion spec, raw =>
    let branchMetas := spec.branches.map fun branch =>
      let childMeta := match lookupNode graph branch.target with
        | none => .leaf
        | some node => wireMetaOfShape graph fuel node.shape
      (branch.wireTag, branch.selector, childMeta)
    let unpackRef := fun ref r => match lookupNode graph ref with
      | none => pure (.raw r)
      | some node => directUnpackShape graph fuel node.shape r
    match selectBranchMeta graph.profile branchMetas raw with
    | none => invariantFailure "validated union branch"
    | some (idx, _, _, _) => directUnpackBranchWith unpackRef spec.branches idx raw

def directUnpack (graph : SemanticGraph) (fuel : Nat) (node : TypeNode) (raw : JsonValue) :
    Except ValidationFailure CodecValue :=
  directUnpackShape graph fuel node.shape raw

private theorem packArrayItemsWith_congr {nullable : Bool} {f g : CodecValue → Except ValidationFailure JsonValue}
    (h : ∀ v, f v = g v) (items : List (Option CodecValue)) :
    packArrayItemsWith nullable f items = packArrayItemsWith nullable g items := by
  induction items with
  | nil => rfl
  | cons head tail ih =>
    cases head with
    | none => simp [packArrayItemsWith, ih]
    | some v => simp [packArrayItemsWith, h v, ih]

private theorem packExtraEntriesWith_congr {nullable : Bool} {f g : CodecValue → Except ValidationFailure JsonValue}
    (h : ∀ v, f v = g v) (extras : List (String × Option CodecValue)) :
    packExtraEntriesWith nullable f extras = packExtraEntriesWith nullable g extras := by
  induction extras with
  | nil => rfl
  | cons entry tail ih =>
    rcases entry with ⟨k, opt⟩
    cases opt with
    | none => simp [packExtraEntriesWith, ih]
    | some v => simp [packExtraEntriesWith, h v, ih]

private theorem unpackArrayItemsWith_congr {nullable : Bool} {f g : JsonValue → Except ValidationFailure CodecValue}
    (h : ∀ r, f r = g r) (items : List JsonValue) :
    unpackArrayItemsWith nullable f items = unpackArrayItemsWith nullable g items := by
  induction items with
  | nil => rfl
  | cons head tail ih =>
    cases head with
    | null =>
      simp only [unpackArrayItemsWith]
      cases nullable <;> simp [h .null, ih]
    | _ => simp [unpackArrayItemsWith, h, ih]

private theorem unpackExtraEntriesWith_congr {nullable : Bool} {f g : JsonValue → Except ValidationFailure CodecValue}
    (h : ∀ r, f r = g r) (entries : List (String × JsonValue)) :
    unpackExtraEntriesWith nullable f entries = unpackExtraEntriesWith nullable g entries := by
  induction entries with
  | nil => rfl
  | cons entry tail ih =>
    rcases entry with ⟨k, v⟩
    cases v with
    | null =>
      simp only [unpackExtraEntriesWith]
      cases nullable <;> simp [h .null, ih]
    | _ => simp [unpackExtraEntriesWith, h, ih]

theorem directPackShape_eq_packBySkeleton (graph : SemanticGraph) :
    ∀ fuel shape val,
      directPackShape graph fuel shape val =
        packBySkeleton graph.profile (skeletonOfShape graph fuel shape) (wireMetaOfShape graph fuel shape) val
  | 0, shape, val => by
    cases shape <;> cases val <;> rfl
  | fuel + 1, shape, val => by
    have ihRef : ∀ ref v,
        (match lookupNode graph ref with
          | none => match v with | .raw j => pure j | _ => invariantFailure "unknown codec value"
          | some node => directPackShape graph fuel node.shape v) =
        packBySkeleton graph.profile
          (match lookupNode graph ref with
            | none => .unknown
            | some node => skeletonOfShape graph fuel node.shape)
          (match lookupNode graph ref with
            | none => .leaf
            | some node => wireMetaOfShape graph fuel node.shape) v := by
      intro ref v
      cases lookupNode graph ref with
      | none => cases v <;> rfl
      | some node => exact directPackShape_eq_packBySkeleton graph fuel node.shape v
    cases shape with
    | boolean _ => cases val <;> rfl
    | integer _ => cases val <;> rfl
    | decimal _ => cases val <;> rfl
    | string _ => cases val <;> rfl
    | bytes _ => cases val <;> rfl
    | rawBody _ => cases val <;> rfl
    | unit => cases val <;> rfl
    | unknown _ => cases val <;> rfl
    | never => cases val <;> rfl
    | «opaque» _ => cases val <;> rfl
    | sealed _ _ => cases val <;> rfl
    | alias target _ =>
      exact ihRef target val
    | array spec =>
      cases val with
      | array items =>
        simp only [directPackShape, skeletonOfShape, wireMetaOfShape, packBySkeleton]
        rw [packArrayItemsWith_congr (ihRef spec.item.typeRef) items]
      | _ => rfl
    | product spec =>
      cases val with
      | product slots extras =>
        simp only [directPackShape, skeletonOfShape, wireMetaOfShape, packBySkeleton]
        have hFields : ∀ (fs : List FieldSpec) (ss : List (CodecSlot CodecValue)),
            directPackFieldsWith
              (fun ref v => match lookupNode graph ref with
                | none => match v with | .raw j => pure j | _ => invariantFailure "unknown codec value"
                | some node => directPackShape graph fuel node.shape v) fs ss =
            packBySkeleton.packFields graph.profile
              (fs.map fun field => (field.slot.required, field.slot.nullable,
                match lookupNode graph field.slot.typeRef with
                | none => .unknown
                | some node => skeletonOfShape graph fuel node.shape))
              (fs.map fun field => (field.wireName,
                match lookupNode graph field.slot.typeRef with
                | none => .leaf
                | some node => wireMetaOfShape graph fuel node.shape)) ss := by
          intro fs
          induction fs with
          | nil => intro ss; cases ss <;> rfl
          | cons f fRest ihF =>
            intro ss
            cases ss with
            | nil => rfl
            | cons s vRest =>
              simp only [List.map_cons, directPackFieldsWith, packBySkeleton.packFields]
              cases s with
              | absent => cases f.slot.required <;> simp [ihF]
              | null => cases f.slot.nullable <;> simp [ihF]
              | present v => simp only [ihRef f.slot.typeRef v, ihF]
        rw [hFields spec.fields slots]
        cases hEx : spec.extras with
        | reject => rfl
        | allow _ elem =>
          simp only [packExtraEntriesWith_congr (ihRef elem.typeRef) extras]
      | _ => rfl
    | taggedUnion spec =>
      cases val with
      | branch idx payload =>
        simp only [directPackShape, skeletonOfShape, wireMetaOfShape, packBySkeleton]
        have hBranch : ∀ (bs : List UnionBranch) (i : Nat) (p : CodecValue),
            directPackBranchWith graph.profile
              (fun ref v => match lookupNode graph ref with
                | none => match v with | .raw j => pure j | _ => invariantFailure "unknown codec value"
                | some node => directPackShape graph fuel node.shape v) bs i p =
            packBySkeleton.packBranch graph.profile
              (bs.map fun branch => (branch.selector == .internalTag,
                match lookupNode graph branch.target with
                | none => .unknown
                | some node => skeletonOfShape graph fuel node.shape))
              (bs.map fun branch => (branch.wireTag, branch.selector,
                match lookupNode graph branch.target with
                | none => .leaf
                | some node => wireMetaOfShape graph fuel node.shape)) i p := by
          intro bs
          induction bs with
          | nil => intro i p; cases i <;> rfl
          | cons b bRest ihB =>
            intro i p
            cases i with
            | zero =>
              simp only [List.map_cons, directPackBranchWith, packBySkeleton.packBranch, ihRef b.target p]
            | succ k =>
              simp only [List.map_cons, directPackBranchWith, packBySkeleton.packBranch, ihB]
        exact hBranch spec.branches idx payload
      | _ => rfl

theorem directPack_eq_packBySkeleton (graph : SemanticGraph) (fuel : Nat) (node : TypeNode) (val : CodecValue) :
    directPack graph fuel node val =
      packBySkeleton graph.profile (skeletonOf graph fuel node) (wireMetaOf graph fuel node) val :=
  directPackShape_eq_packBySkeleton graph fuel node.shape val

theorem directUnpackShape_eq_unpackBySkeleton (graph : SemanticGraph) :
    ∀ fuel shape raw,
      directUnpackShape graph fuel shape raw =
        unpackBySkeleton graph.profile (skeletonOfShape graph fuel shape) (wireMetaOfShape graph fuel shape) raw
  | 0, shape, raw => by
    cases shape <;> cases raw <;> rfl
  | fuel + 1, shape, raw => by
    have ihRef : ∀ ref r,
        (match lookupNode graph ref with
          | none => pure (.raw r)
          | some node => directUnpackShape graph fuel node.shape r) =
        unpackBySkeleton graph.profile
          (match lookupNode graph ref with
            | none => .unknown
            | some node => skeletonOfShape graph fuel node.shape)
          (match lookupNode graph ref with
            | none => .leaf
            | some node => wireMetaOfShape graph fuel node.shape) r := by
      intro ref r
      cases lookupNode graph ref with
      | none => rfl
      | some node => exact directUnpackShape_eq_unpackBySkeleton graph fuel node.shape r
    cases shape with
    | boolean _ => cases raw <;> rfl
    | integer _ => rfl
    | decimal _ => cases raw <;> rfl
    | string _ => rfl
    | bytes _ => rfl
    | rawBody _ => rfl
    | unit => cases raw <;> rfl
    | unknown _ => rfl
    | never => rfl
    | «opaque» _ => rfl
    | sealed _ _ => rfl
    | alias target _ =>
      exact ihRef target raw
    | array spec =>
      cases raw with
      | arr items =>
        simp only [directUnpackShape, skeletonOfShape, wireMetaOfShape, unpackBySkeleton]
        rw [unpackArrayItemsWith_congr (ihRef spec.item.typeRef) items]
      | _ => rfl
    | product spec =>
      cases raw with
      | obj members =>
        simp only [directUnpackShape, skeletonOfShape, wireMetaOfShape, unpackBySkeleton]
        have hFields : ∀ (fs : List FieldSpec),
            directUnpackFieldsWith
              (fun ref r => match lookupNode graph ref with
                | none => pure (.raw r)
                | some node => directUnpackShape graph fuel node.shape r) fs members =
            unpackBySkeleton.unpackFields graph.profile
              (fs.map fun field => (field.slot.required, field.slot.nullable,
                match lookupNode graph field.slot.typeRef with
                | none => .unknown
                | some node => skeletonOfShape graph fuel node.shape))
              (fs.map fun field => (field.wireName,
                match lookupNode graph field.slot.typeRef with
                | none => .leaf
                | some node => wireMetaOfShape graph fuel node.shape)) members := by
          intro fs
          induction fs with
          | nil => rfl
          | cons f fRest ihF =>
            simp only [List.map_cons, directUnpackFieldsWith, unpackBySkeleton.unpackFields]
            cases fieldValue members f.wireName with
            | absent => cases f.slot.required <;> simp [ihF]
            | null => cases f.slot.nullable <;> simp [ihF]
            | present r => simp only [ihRef f.slot.typeRef r, ihF]
        rw [hFields spec.fields]
        have hKeys : (spec.fields.map fun field => field.wireName) =
            List.map Prod.fst (spec.fields.map fun field => (field.wireName,
              match lookupNode graph field.slot.typeRef with
              | none => WireNodeMeta.leaf
              | some node => wireMetaOfShape graph fuel node.shape)) := by
          simp [List.map_map, Function.comp_def]
        rw [← hKeys]
        cases hEx : spec.extras with
        | reject => rfl
        | allow _ elem =>
          simp only [unpackExtraEntriesWith_congr (ihRef elem.typeRef)]
      | _ => rfl
    | taggedUnion spec =>
      simp only [directUnpackShape, skeletonOfShape, wireMetaOfShape, unpackBySkeleton]
      cases selectBranchMeta graph.profile
          (spec.branches.map fun branch => (branch.wireTag, branch.selector,
            match lookupNode graph branch.target with
            | none => .leaf
            | some node => wireMetaOfShape graph fuel node.shape)) raw with
      | none => rfl
      | some entry =>
        rcases entry with ⟨idx, _, _, _⟩
        have hBranch : ∀ (bs : List UnionBranch) (i : Nat),
            directUnpackBranchWith
              (fun ref r => match lookupNode graph ref with
                | none => pure (.raw r)
                | some node => directUnpackShape graph fuel node.shape r) bs i raw =
            unpackBySkeleton.unpackBranch graph.profile
              (bs.map fun branch => (branch.selector == .internalTag,
                match lookupNode graph branch.target with
                | none => .unknown
                | some node => skeletonOfShape graph fuel node.shape))
              (bs.map fun branch => (branch.wireTag, branch.selector,
                match lookupNode graph branch.target with
                | none => .leaf
                | some node => wireMetaOfShape graph fuel node.shape)) i raw := by
          intro bs
          induction bs with
          | nil => intro i; cases i <;> rfl
          | cons b bRest ihB =>
            intro i
            cases i with
            | zero =>
              simp only [List.map_cons, directUnpackBranchWith, unpackBySkeleton.unpackBranch, ihRef b.target raw]
            | succ k =>
              simp only [List.map_cons, directUnpackBranchWith, unpackBySkeleton.unpackBranch, ihB]
        exact hBranch spec.branches idx

theorem directUnpack_eq_unpackBySkeleton (graph : SemanticGraph) (fuel : Nat) (node : TypeNode) (raw : JsonValue) :
    directUnpack graph fuel node raw =
      unpackBySkeleton graph.profile (skeletonOf graph fuel node) (wireMetaOf graph fuel node) raw :=
  directUnpackShape_eq_unpackBySkeleton graph fuel node.shape raw

abbrev PackBehavior := WireNodeMeta → CodecValue → Except ValidationFailure JsonValue
abbrev UnpackBehavior := WireNodeMeta → JsonValue → Except ValidationFailure CodecValue

def metaPack (graph : SemanticGraph) (fuel : Nat) (node : TypeNode) : PackBehavior :=
  packBySkeleton graph.profile (skeletonOf graph fuel node)

def metaUnpack (graph : SemanticGraph) (fuel : Nat) (node : TypeNode) : UnpackBehavior :=
  unpackBySkeleton graph.profile (skeletonOf graph fuel node)

abbrev PackObsValue := Sum QuotientSkeleton PackBehavior
abbrev UnpackObsValue := Sum QuotientSkeleton UnpackBehavior

def packObsDomain (graph : SemanticGraph) (fuel : Nat) : ObservationFamily TypeNode PackObsValue :=
  [fun node => Sum.inl (skeletonOf graph fuel node)]

def packObsCodomain : ObservationFamily PackBehavior PackObsValue :=
  [fun behavior => Sum.inr behavior]

def unpackObsDomain (graph : SemanticGraph) (fuel : Nat) : ObservationFamily TypeNode UnpackObsValue :=
  [fun node => Sum.inl (skeletonOf graph fuel node)]

def unpackObsCodomain : ObservationFamily UnpackBehavior UnpackObsValue :=
  [fun behavior => Sum.inr behavior]

theorem obsEquiv_packObsDomain_iff (graph : SemanticGraph) (fuel : Nat) (n₁ n₂ : TypeNode) :
    ObsEquiv (packObsDomain graph fuel) n₁ n₂ ↔ skeletonOf graph fuel n₁ = skeletonOf graph fuel n₂ := by
  constructor
  · intro h
    have hEq := h (fun node => Sum.inl (skeletonOf graph fuel node)) (List.mem_cons_self ..)
    exact Sum.inl.inj hEq
  · intro h o ho
    simp only [packObsDomain, List.mem_singleton] at ho
    subst ho
    exact congrArg Sum.inl h

theorem obsEquiv_packObsCodomain_iff (b₁ b₂ : PackBehavior) :
    ObsEquiv packObsCodomain b₁ b₂ ↔ b₁ = b₂ := by
  constructor
  · intro h
    have hEq := h (fun b => Sum.inr b) (List.mem_cons_self ..)
    exact Sum.inr.inj hEq
  · intro h o ho
    simp only [packObsCodomain, List.mem_singleton] at ho
    subst ho
    exact congrArg Sum.inr h

theorem obsEquiv_unpackObsDomain_iff (graph : SemanticGraph) (fuel : Nat) (n₁ n₂ : TypeNode) :
    ObsEquiv (unpackObsDomain graph fuel) n₁ n₂ ↔ skeletonOf graph fuel n₁ = skeletonOf graph fuel n₂ := by
  constructor
  · intro h
    have hEq := h (fun node => Sum.inl (skeletonOf graph fuel node)) (List.mem_cons_self ..)
    exact Sum.inl.inj hEq
  · intro h o ho
    simp only [unpackObsDomain, List.mem_singleton] at ho
    subst ho
    exact congrArg Sum.inl h

theorem obsEquiv_unpackObsCodomain_iff (b₁ b₂ : UnpackBehavior) :
    ObsEquiv unpackObsCodomain b₁ b₂ ↔ b₁ = b₂ := by
  constructor
  · intro h
    have hEq := h (fun b => Sum.inr b) (List.mem_cons_self ..)
    exact Sum.inr.inj hEq
  · intro h o ho
    simp only [unpackObsCodomain, List.mem_singleton] at ho
    subst ho
    exact congrArg Sum.inr h

theorem metaPack_congruent (graph : SemanticGraph) (fuel : Nat) :
    CongruentMap (metaPack graph fuel) (packObsDomain graph fuel) packObsCodomain := by
  intro n₁ n₂ h
  have hSkel := (obsEquiv_packObsDomain_iff graph fuel n₁ n₂).mp h
  apply (obsEquiv_packObsCodomain_iff ..).mpr
  simp only [metaPack, hSkel]

theorem metaUnpack_congruent (graph : SemanticGraph) (fuel : Nat) :
    CongruentMap (metaUnpack graph fuel) (unpackObsDomain graph fuel) unpackObsCodomain := by
  intro n₁ n₂ h
  have hSkel := (obsEquiv_unpackObsDomain_iff graph fuel n₁ n₂).mp h
  apply (obsEquiv_unpackObsCodomain_iff ..).mpr
  simp only [metaUnpack, hSkel]

def quotientPack (graph : SemanticGraph) (fuel : Nat) :
    ObsQuotient (packObsDomain graph fuel) → ObsQuotient packObsCodomain :=
  liftMap (metaPack_congruent graph fuel)

def quotientUnpack (graph : SemanticGraph) (fuel : Nat) :
    ObsQuotient (unpackObsDomain graph fuel) → ObsQuotient unpackObsCodomain :=
  liftMap (metaUnpack_congruent graph fuel)

theorem quotientPack_commutes (graph : SemanticGraph) (fuel : Nat) (node : TypeNode) :
    q packObsCodomain (metaPack graph fuel node) =
      quotientPack graph fuel (q (packObsDomain graph fuel) node) :=
  commute_map (metaPack_congruent graph fuel) node

theorem quotientUnpack_commutes (graph : SemanticGraph) (fuel : Nat) (node : TypeNode) :
    q unpackObsCodomain (metaUnpack graph fuel node) =
      quotientUnpack graph fuel (q (unpackObsDomain graph fuel) node) :=
  commute_map (metaUnpack_congruent graph fuel) node

theorem quotientPack_rep_independent (graph : SemanticGraph) (fuel : Nat) (n₁ n₂ : TypeNode)
    (h : skeletonOf graph fuel n₁ = skeletonOf graph fuel n₂) :
    quotientPack graph fuel (q (packObsDomain graph fuel) n₁) =
      quotientPack graph fuel (q (packObsDomain graph fuel) n₂) := by
  have hq : q (packObsDomain graph fuel) n₁ = q (packObsDomain graph fuel) n₂ :=
    q_eq_iff.mpr ((obsEquiv_packObsDomain_iff graph fuel n₁ n₂).mpr h)
  exact congrArg (quotientPack graph fuel) hq

theorem quotientUnpack_rep_independent (graph : SemanticGraph) (fuel : Nat) (n₁ n₂ : TypeNode)
    (h : skeletonOf graph fuel n₁ = skeletonOf graph fuel n₂) :
    quotientUnpack graph fuel (q (unpackObsDomain graph fuel) n₁) =
      quotientUnpack graph fuel (q (unpackObsDomain graph fuel) n₂) := by
  have hq : q (unpackObsDomain graph fuel) n₁ = q (unpackObsDomain graph fuel) n₂ :=
    q_eq_iff.mpr ((obsEquiv_unpackObsDomain_iff graph fuel n₁ n₂).mpr h)
  exact congrArg (quotientUnpack graph fuel) hq

def extractPackBehavior : ObsQuotient packObsCodomain → PackBehavior :=
  Quotient.lift id (fun b₁ b₂ h => (obsEquiv_packObsCodomain_iff b₁ b₂).mp h)

def extractUnpackBehavior : ObsQuotient unpackObsCodomain → UnpackBehavior :=
  Quotient.lift id (fun b₁ b₂ h => (obsEquiv_unpackObsCodomain_iff b₁ b₂).mp h)

theorem quotientPack_applied_eq_directPack (graph : SemanticGraph) (fuel : Nat)
    (node : TypeNode) (val : CodecValue) :
    extractPackBehavior (quotientPack graph fuel (q (packObsDomain graph fuel) node))
      (wireMetaOf graph fuel node) val = directPack graph fuel node val := by
  rw [← quotientPack_commutes]
  exact (directPack_eq_packBySkeleton graph fuel node val).symm

theorem quotientUnpack_applied_eq_directUnpack (graph : SemanticGraph) (fuel : Nat)
    (node : TypeNode) (raw : JsonValue) :
    extractUnpackBehavior (quotientUnpack graph fuel (q (unpackObsDomain graph fuel) node))
      (wireMetaOf graph fuel node) raw = directUnpack graph fuel node raw := by
  rw [← quotientUnpack_commutes]
  exact (directUnpack_eq_unpackBySkeleton graph fuel node raw).symm

def directConstruct (graph : SemanticGraph) (fuel : Nat) (node : TypeNode) (val : CodecValue) :
    Except ValidationFailure (CheckedValue JsonValue graph node.ref id) := do
  let raw ← directPack graph fuel node val
  Necoherence.SemanticCodec.construct graph node.ref id raw

def quotientSurfaceConstruct (graph : SemanticGraph) (fuel : Nat)
    (publicSurface : TypeRef → Bool) (node : TypeNode) (val : CodecValue) :
    Option (Except ValidationFailure (CheckedValue JsonValue graph node.ref id)) :=
  if publicSurface node.ref then
    some do
      let raw ← extractPackBehavior (quotientPack graph fuel (q (packObsDomain graph fuel) node))
        (wireMetaOf graph fuel node) val
      Necoherence.SemanticCodec.construct graph node.ref id raw
  else
    none

theorem publicSurface_checkedValue_preserved (graph : SemanticGraph) (fuel : Nat)
    (publicSurface : TypeRef → Bool) (node : TypeNode) (hPublic : publicSurface node.ref = true)
    (val : CodecValue) :
    quotientSurfaceConstruct graph fuel publicSurface node val =
      some (directConstruct graph fuel node val) := by
  unfold quotientSurfaceConstruct directConstruct
  rw [hPublic, if_pos rfl, quotientPack_applied_eq_directPack]

theorem publicSurface_anonymous_construct_suppressed (graph : SemanticGraph) (fuel : Nat)
    (publicSurface : TypeRef → Bool) (node : TypeNode) (hAnon : publicSurface node.ref = false)
    (val : CodecValue) :
    quotientSurfaceConstruct graph fuel publicSurface node val = none := by
  unfold quotientSurfaceConstruct
  simp [hAnon]

def directDecode (graph : SemanticGraph) (fuel : Nat) (node : TypeNode) (raw : JsonValue) :
    Except ValidationFailure CodecValue := do
  let checked ← Necoherence.SemanticCodec.construct graph node.ref id raw
  directUnpack graph fuel node checked.value

def quotientSurfaceDecode (graph : SemanticGraph) (fuel : Nat)
    (publicSurface : TypeRef → Bool) (node : TypeNode) (raw : JsonValue) :
    Option (Except ValidationFailure CodecValue) :=
  if publicSurface node.ref then
    some do
      let checked ← Necoherence.SemanticCodec.construct graph node.ref id raw
      extractUnpackBehavior (quotientUnpack graph fuel (q (unpackObsDomain graph fuel) node))
        (wireMetaOf graph fuel node) checked.value
  else
    none

theorem publicSurface_decode_preserved (graph : SemanticGraph) (fuel : Nat)
    (publicSurface : TypeRef → Bool) (node : TypeNode) (hPublic : publicSurface node.ref = true)
    (raw : JsonValue) :
    quotientSurfaceDecode graph fuel publicSurface node raw =
      some (directDecode graph fuel node raw) := by
  unfold quotientSurfaceDecode directDecode
  rw [hPublic, if_pos rfl]
  cases hCheck : Necoherence.SemanticCodec.construct graph node.ref id raw with
  | error e => rfl
  | ok checked =>
    simp [Bind.bind, Except.bind, quotientUnpack_applied_eq_directUnpack]

theorem publicSurface_anonymous_decode_suppressed (graph : SemanticGraph) (fuel : Nat)
    (publicSurface : TypeRef → Bool) (node : TypeNode) (hAnon : publicSurface node.ref = false)
    (raw : JsonValue) :
    quotientSurfaceDecode graph fuel publicSurface node raw = none := by
  unfold quotientSurfaceDecode
  simp [hAnon]

def directRoundtripDecodeEncode (graph : SemanticGraph) (fuel : Nat) (node : TypeNode)
    (raw : JsonValue) :
    Except ValidationFailure (CheckedValue JsonValue graph node.ref id) := do
  let decoded ← directDecode graph fuel node raw
  directConstruct graph fuel node decoded

def quotientSurfaceRoundtripDecodeEncode (graph : SemanticGraph) (fuel : Nat)
    (publicSurface : TypeRef → Bool) (node : TypeNode) (raw : JsonValue) :
    Option (Except ValidationFailure (CheckedValue JsonValue graph node.ref id)) := do
  let decRes ← quotientSurfaceDecode graph fuel publicSurface node raw
  match decRes with
  | .error e => some (.error e)
  | .ok decoded => quotientSurfaceConstruct graph fuel publicSurface node decoded

theorem publicSurface_roundtrip_decode_encode_preserved (graph : SemanticGraph) (fuel : Nat)
    (publicSurface : TypeRef → Bool) (node : TypeNode) (hPublic : publicSurface node.ref = true)
    (raw : JsonValue) :
    quotientSurfaceRoundtripDecodeEncode graph fuel publicSurface node raw =
      some (directRoundtripDecodeEncode graph fuel node raw) := by
  unfold quotientSurfaceRoundtripDecodeEncode directRoundtripDecodeEncode
  rw [publicSurface_decode_preserved graph fuel publicSurface node hPublic raw]
  cases hDec : directDecode graph fuel node raw with
  | error e => rfl
  | ok decoded =>
    simp [Bind.bind, Option.bind, Except.bind,
      publicSurface_checkedValue_preserved graph fuel publicSurface node hPublic decoded]

def directRoundtripEncodeDecode (graph : SemanticGraph) (fuel : Nat) (node : TypeNode)
    (val : CodecValue) :
    Except ValidationFailure CodecValue := do
  let checked ← directConstruct graph fuel node val
  directDecode graph fuel node checked.value

def quotientSurfaceRoundtripEncodeDecode (graph : SemanticGraph) (fuel : Nat)
    (publicSurface : TypeRef → Bool) (node : TypeNode) (val : CodecValue) :
    Option (Except ValidationFailure CodecValue) := do
  let encRes ← quotientSurfaceConstruct graph fuel publicSurface node val
  match encRes with
  | .error e => some (.error e)
  | .ok checked => quotientSurfaceDecode graph fuel publicSurface node checked.value

theorem publicSurface_roundtrip_encode_decode_preserved (graph : SemanticGraph) (fuel : Nat)
    (publicSurface : TypeRef → Bool) (node : TypeNode) (hPublic : publicSurface node.ref = true)
    (val : CodecValue) :
    quotientSurfaceRoundtripEncodeDecode graph fuel publicSurface node val =
      some (directRoundtripEncodeDecode graph fuel node val) := by
  unfold quotientSurfaceRoundtripEncodeDecode directRoundtripEncodeDecode
  rw [publicSurface_checkedValue_preserved graph fuel publicSurface node hPublic val]
  cases hEnc : directConstruct graph fuel node val with
  | error e => rfl
  | ok checked =>
    simp [Bind.bind, Option.bind, Except.bind,
      publicSurface_decode_preserved graph fuel publicSurface node hPublic checked.value]

end NecoherenceTools.StructuralQuotient
