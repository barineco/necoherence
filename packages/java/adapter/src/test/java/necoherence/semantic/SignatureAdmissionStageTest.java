// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: MIT

package necoherence.semantic;

import static necoherence.semantic.SemanticGeneration.*;
import static necoherence.semantic.SemanticValues.*;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.util.ArrayList;
import java.util.List;
import necoherence.semantic.SemanticGeneration.GenerationFailureKind;
import necoherence.semantic.WireFailure.Syntax;
import necoherence.semantic.WireFailure.UnknownField;
import org.junit.jupiter.api.Test;

final class SignatureAdmissionStageTest {
    private static final WireValue ENTRIES = SemanticLibraryFixture.entries;

    private static WireValue library() { return SemanticLibraryFixture.library(); }

    private static WireValue withNodes(WireValue library, List<WireValue> added) {
        List<WireValue> nodes = new ArrayList<>(a(f(library, "nodes")));
        nodes.addAll(added);
        return SemanticLibraryFixture.replace(library, "nodes", arr(nodes));
    }

    private static WireValue aliasNode(String id, String target) {
        return obj("id", str(id), "shape", fields("Alias", obj("target", str(target))));
    }

    private static WireValue basisFor(WireValue library, WireValue composition) {
        return TypeSignatures.computeBasis(library, ENTRIES, composition);
    }

    private static List<Member> exchangeMembers(WireValue library, WireValue composition) {
        return new ArrayList<>(List.of(new Member("schema", str("ncoh-checked-generation@5")),
                new Member("basis", basisFor(library, composition)), new Member("signatures", library),
                new Member("composition", composition), new Member("entrypoints", ENTRIES)));
    }

    private static CheckedGeneration admit(WireValue library, WireValue composition) throws GenerationFailure {
        return TypeSignatures.admitGeneration(new GenerationBasis(basisFor(library, composition), nil(composition) ? null : GoalObservations.of(composition)),
                encodeWire(new ObjectValue(exchangeMembers(library, composition))));
    }

    private static GenerationFailure rejected(WireValue library, WireValue composition) {
        return assertThrows(GenerationFailure.class, () -> admit(library, composition));
    }

    private static GenerationFailure rejectedExchange(List<Member> members) {
        WireValue library = library();
        return assertThrows(GenerationFailure.class, () -> TypeSignatures.admitGeneration(
                new GenerationBasis(basisFor(library, NIL), null), encodeWire(new ObjectValue(members))));
    }

    private static List<Member> replaced(List<Member> members, String key, WireValue value) {
        return members.stream().map(member -> member.key().equals(key) ? new Member(key, value) : member).toList();
    }

    @Test void profileFailureOutranksDuplicateNodeIdentity() {
        WireValue library = library();
        WireValue reference = f(f(library, "profile"), "reference");
        WireValue profile = SemanticLibraryFixture.replace(f(library, "profile"), "reference",
                SemanticLibraryFixture.replace(reference, "identity", str("")));
        WireValue broken = SemanticLibraryFixture.replace(withNodes(library, List.of(a(f(library, "nodes")).get(0))),
                "profile", profile);
        GenerationFailure failure = rejected(broken, NIL);
        assertEquals(GenerationFailureKind.LIBRARY, failure.kind());
        assertEquals("PR01", failure.condition());
    }

    @Test void duplicateNodeIdentityIsTheLibraryPredicateLb01() {
        WireValue library = library();
        GenerationFailure failure = rejected(withNodes(library, List.of(a(f(library, "nodes")).get(0))), NIL);
        assertEquals(GenerationFailureKind.LIBRARY, failure.kind());
        assertEquals("LB01", failure.condition());
    }

    @Test void aliasCycleIsAdmittedAndLeavesNoResolvedShape() throws Exception {
        WireValue cyclic = withNodes(library(), List.of(aliasNode("loop-a", "loop-b"), aliasNode("loop-b", "loop-a")));
        assertNull(ResolvedShapeAccess.resolve(admit(cyclic, NIL).valueContext(), TypeSignatures.typeReference("loop-a")));
        WireValue selfLoop = withNodes(library(), List.of(aliasNode("loop-self", "loop-self")));
        assertNull(ResolvedShapeAccess.resolve(admit(selfLoop, NIL).valueContext(), TypeSignatures.typeReference("loop-self")));
    }

    @Test void compositionKeysAreCheckedBeforeTheProblemIsDecoded() {
        WireValue extra = obj("problem", obj(), "derivation", obj(), "extra", str("x"));
        GenerationFailure unknown = rejected(library(), extra);
        assertEquals(GenerationFailureKind.COMPOSITION_WIRE, unknown.kind());
        assertEquals(new UnknownField("$.extra", "extra"), unknown.wireFailure());
        GenerationFailure missing = rejected(library(), obj("problem", obj()));
        assertEquals(GenerationFailureKind.COMPOSITION_WIRE, missing.kind());
        assertEquals(new Syntax("$.derivation", "missing field"), missing.wireFailure());
    }

    @Test void schemaMismatchReportsTheClosedKeysBeforeTheSchema() {
        List<Member> mismatched = replaced(exchangeMembers(library(), NIL), "schema", str("ncoh-checked-generation@9"));
        GenerationFailure schema = rejectedExchange(mismatched);
        assertEquals(GenerationFailureKind.UNSUPPORTED_SCHEMA, schema.kind());
        List<Member> extra = new ArrayList<>(mismatched);
        extra.add(new Member("extra", num(java.math.BigInteger.ONE)));
        GenerationFailure unknown = rejectedExchange(extra);
        assertEquals(GenerationFailureKind.EXCHANGE_WIRE, unknown.kind());
        assertEquals(new UnknownField("$.extra", "extra"), unknown.wireFailure());
        List<Member> missing = mismatched.stream().filter(member -> !member.key().equals("entrypoints")).toList();
        GenerationFailure absent = rejectedExchange(missing);
        assertEquals(GenerationFailureKind.EXCHANGE_WIRE, absent.kind());
        assertInstanceOf(Syntax.class, absent.wireFailure());
        assertEquals("$.entrypoints", absent.wireFailure().path());
        List<Member> both = new ArrayList<>(missing);
        both.add(new Member("extra", num(java.math.BigInteger.ONE)));
        assertEquals(new UnknownField("$.extra", "extra"), rejectedExchange(both).wireFailure());
    }

    @Test void deepExactJsonInAnAnnotationIsReadWithoutAFixedNestingLimit() {
        WireValue library = library();
        List<WireValue> annotations = new ArrayList<>(a(f(library, "annotations")));
        annotations.add(obj("target", variant("Library"), "key", str("deep"), "value", str("@@DEEP@@")));
        WireValue annotated = SemanticLibraryFixture.replace(library, "annotations", arr(annotations));
        List<Member> members = replaced(exchangeMembers(library, NIL), "signatures", annotated);
        int depth = 5_000;
        String deep = "{\"tag\":\"Array\",\"items\":[".repeat(depth) + "{\"tag\":\"Null\"}" + "]}".repeat(depth);
        String text = encodeWire(new ObjectValue(members)).replace("\"@@DEEP@@\"", deep);
        GenerationFailure[] failure = new GenerationFailure[1];
        Throwable[] unexpected = new Throwable[1];
        Thread reader = new Thread(null, () -> {
            try { TypeSignatures.admitGeneration(new GenerationBasis(basisFor(library, NIL), null), text); }
            catch (GenerationFailure rejected) { failure[0] = rejected; }
            catch (Throwable thrown) { unexpected[0] = thrown; }
        }, "deep-annotation", 256L << 20);
        reader.start();
        try { reader.join(); } catch (InterruptedException interrupted) { throw new IllegalStateException(interrupted); }
        assertEquals(null, unexpected[0]);
        assertEquals(GenerationFailureKind.CERTIFICATE, failure[0].kind());
    }

    @Test
    void compressedGraphHandlesRfcVectorsAndFailureKinds() throws Exception {
        byte[] payload = ("AB".repeat(200) + "0123456789!@#$%^&*()").getBytes(java.nio.charset.StandardCharsets.UTF_8);
        java.io.ByteArrayOutputStream gzOut = new java.io.ByteArrayOutputStream();
        try (java.util.zip.GZIPOutputStream gzos = new java.util.zip.GZIPOutputStream(gzOut)) {
            gzos.write(payload);
        }
        byte[] standardGz = gzOut.toByteArray();
        org.junit.jupiter.api.Assertions.assertArrayEquals(payload, TypeSignatures.gunzipSingleMember(standardGz, TypeSignatures.DEFAULT_MAX_DECOMPRESSED_BYTES));
        org.junit.jupiter.api.Assertions.assertArrayEquals(payload, TypeSignatures.gunzipSingleMember(standardGz, payload.length));
        TypeSignatures.CompressedGraphFailure over = assertThrows(
            TypeSignatures.CompressedGraphFailure.class,
            () -> TypeSignatures.gunzipSingleMember(standardGz, payload.length - 1)
        );
        assertEquals(TypeSignatures.CompressedGraphFailure.Kind.SIZE_LIMIT_EXCEEDED, over.kind());

        java.io.ByteArrayOutputStream hdr = new java.io.ByteArrayOutputStream();
        hdr.write(new byte[]{0x1F, (byte) 0x8B, 8, 0x02 | 0x04 | 0x08 | 0x10, 0, 0, 0, 0, 0, (byte) 255, 2, 0, 'E', 'X'});
        hdr.write("a.json\0note\0".getBytes(java.nio.charset.StandardCharsets.US_ASCII));
        java.util.zip.CRC32 hcrc = new java.util.zip.CRC32();
        byte[] hdrBytes = hdr.toByteArray();
        hcrc.update(hdrBytes);
        int hcrc16 = (int) (hcrc.getValue() & 0xFFFFL);
        hdr.write(hcrc16 & 0xFF);
        hdr.write((hcrc16 >>> 8) & 0xFF);
        java.util.zip.Deflater stored = new java.util.zip.Deflater(java.util.zip.Deflater.NO_COMPRESSION, true);
        stored.setInput(payload);
        stored.finish();
        byte[] defBuf = new byte[payload.length + 64];
        int defLen = stored.deflate(defBuf);
        stored.end();
        hdr.write(defBuf, 0, defLen);
        java.util.zip.CRC32 pcrc = new java.util.zip.CRC32();
        pcrc.update(payload);
        long c = pcrc.getValue();
        long s = payload.length;
        hdr.write(new byte[]{
            (byte) (c & 0xFF), (byte) ((c >>> 8) & 0xFF), (byte) ((c >>> 16) & 0xFF), (byte) ((c >>> 24) & 0xFF),
            (byte) (s & 0xFF), (byte) ((s >>> 8) & 0xFF), (byte) ((s >>> 16) & 0xFF), (byte) ((s >>> 24) & 0xFF)
        });
        byte[] withHeaders = hdr.toByteArray();
        org.junit.jupiter.api.Assertions.assertArrayEquals(payload, TypeSignatures.gunzipSingleMember(withHeaders, 4096));

        byte[] badHcrc = withHeaders.clone();
        badHcrc[hdrBytes.length + 1] ^= (byte) 0xFF;
        assertEquals(TypeSignatures.CompressedGraphFailure.Kind.DECOMPRESSION,
            assertThrows(TypeSignatures.CompressedGraphFailure.class, () -> TypeSignatures.gunzipSingleMember(badHcrc, 4096)).kind());

        byte[] badCm = standardGz.clone();
        badCm[2] = 7;
        assertEquals(TypeSignatures.CompressedGraphFailure.Kind.DECOMPRESSION,
            assertThrows(TypeSignatures.CompressedGraphFailure.class, () -> TypeSignatures.gunzipSingleMember(badCm, 4096)).kind());

        byte[] badFlg = standardGz.clone();
        badFlg[3] = 0x20;
        assertEquals(TypeSignatures.CompressedGraphFailure.Kind.DECOMPRESSION,
            assertThrows(TypeSignatures.CompressedGraphFailure.class, () -> TypeSignatures.gunzipSingleMember(badFlg, 4096)).kind());

        byte[] trailing = java.util.Arrays.copyOf(standardGz, standardGz.length + 1);
        assertEquals(TypeSignatures.CompressedGraphFailure.Kind.DECOMPRESSION,
            assertThrows(TypeSignatures.CompressedGraphFailure.class, () -> TypeSignatures.gunzipSingleMember(trailing, 4096)).kind());

        byte[] multi = new byte[standardGz.length * 2];
        System.arraycopy(standardGz, 0, multi, 0, standardGz.length);
        System.arraycopy(standardGz, 0, multi, standardGz.length, standardGz.length);
        assertEquals(TypeSignatures.CompressedGraphFailure.Kind.DECOMPRESSION,
            assertThrows(TypeSignatures.CompressedGraphFailure.class, () -> TypeSignatures.gunzipSingleMember(multi, 4096)).kind());

        WireValue lib = library();
        GenerationBasis expected = new GenerationBasis(basisFor(lib, NIL), null);
        GenerationBasis expectedCopy = GenerationBasis.decode(expected.encode());
        assertEquals(expected, expectedCopy);
        assertEquals(expected.hashCode(), expectedCopy.hashCode());

        java.io.ByteArrayOutputStream badUtf8Out = new java.io.ByteArrayOutputStream();
        try (java.util.zip.GZIPOutputStream gzos = new java.util.zip.GZIPOutputStream(badUtf8Out)) {
            gzos.write(new byte[]{(byte) 0xFF, (byte) 0xFE, (byte) 0xFD});
        }
        byte[] badUtf8Gz = badUtf8Out.toByteArray();
        assertEquals(TypeSignatures.CompressedGraphFailure.Kind.ASSET_DIGEST_MISMATCH,
            assertThrows(TypeSignatures.CompressedGraphFailure.class, () -> TypeSignatures.admitCompressedGeneration(expected, "0".repeat(64), badUtf8Gz)).kind());
        assertEquals(TypeSignatures.CompressedGraphFailure.Kind.INVALID_UTF8,
            assertThrows(TypeSignatures.CompressedGraphFailure.class, () -> TypeSignatures.admitCompressedGeneration(expected, TypeSignatures.compressedGraphSha256(badUtf8Gz), badUtf8Gz)).kind());

        java.io.ByteArrayOutputStream badJsonOut = new java.io.ByteArrayOutputStream();
        try (java.util.zip.GZIPOutputStream gzos = new java.util.zip.GZIPOutputStream(badJsonOut)) {
            gzos.write("{bad-json".getBytes(java.nio.charset.StandardCharsets.UTF_8));
        }
        byte[] badJsonGz = badJsonOut.toByteArray();
        TypeSignatures.CompressedGraphFailure genErr = assertThrows(
            TypeSignatures.CompressedGraphFailure.class,
            () -> TypeSignatures.admitCompressedGeneration(expected, TypeSignatures.compressedGraphSha256(badJsonGz), badJsonGz)
        );
        assertEquals(TypeSignatures.CompressedGraphFailure.Kind.GENERATION, genErr.kind());
        org.junit.jupiter.api.Assertions.assertNotNull(genErr.generationFailure());
    }
}
