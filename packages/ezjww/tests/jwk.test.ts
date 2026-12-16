import { readFileSync, readdirSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, expectTypeOf, it } from "vitest";
import * as raw from "../wasm/ezjww_wasm";
import {
  detectFileFormat, isJwcFile, isJwkFile, isJwsFile, isJwwFile, readCadDocument,
  readDocument, readDxfDocument, readDxfString, readJwkDocument, readJwkHeader,
  type JwkDocument, type JwkHeader,
} from "../src/index";

const root = resolve(__dirname, "../../../jwk_samples/native");
const files = readdirSync(root).filter(name => name.endsWith(".jwk")).sort();
const sample = (name = "m01.jwk") => readFileSync(resolve(root, name));

describe("JWK registered symbols", () => {
  it.each(files)("dispatches %s through the shared and dedicated APIs", name => {
    const bytes = sample(name);
    expect(isJwkFile(bytes)).toBe(true);
    expect([isJwcFile, isJwwFile, isJwsFile].some(test => test(bytes))).toBe(false);
    expect(detectFileFormat(bytes)).toBe("jwk");
    const cad = readCadDocument(bytes);
    const doc = readJwkDocument(bytes);
    expect(cad).toEqual({ format: "jwk", document: doc });
    if (cad.format === "jwk") {
      expectTypeOf(cad.document).toEqualTypeOf<JwkDocument>();
      expectTypeOf(cad.document.header).toEqualTypeOf<JwkHeader>();
    }
    expect(doc.header).toEqual(readJwkHeader(bytes.subarray(0, 400)));
    expect(doc.header.source_version).toBeNull();
    expect(doc.header.raw_bytes).toEqual([...bytes.subarray(0, 400)]);
    expect(doc.header.layout.declared_end).toBe(bytes.length);
    expect(doc.diagnostics).toEqual([]);
    expect(doc.trailing_data).toBeNull();
    expect(doc.text_encoding).toBe("cp932");
    expect(raw.readJwkDocument(bytes)).toEqual(doc);
    expect(raw.readDxfDocument(bytes, false, 32)).toEqual(readDxfDocument(bytes));
    expect(() => readDocument(bytes)).toThrow();
  });

  it("keeps source coordinates separate from the paper view", () => {
    const bytes = sample("m50.jwk");
    const doc = readJwkDocument(bytes);
    expect(doc.reference_base).toBe(0x40000000);
    expect(doc.entities[0]).toMatchObject({ type: "line", end: { x: 1500, y: 0 } });
    expect(doc.entities[5]).toMatchObject({
      type: "point", layer: { group: 1, layer: 5 }, position: { x: -4250, y: -2750 },
    });
    expect(doc.entities[6]).toMatchObject({
      type: "text", content: "配管A12", string_reference: 0x40000000,
      string_source: { byte_offset: 590, byte_length: 8 },
    });
    expect(doc.entities[7]).toMatchObject({ type: "text", content: "ABCｶﾅ" });
    const dxf = readDxfDocument(bytes);
    expect(dxf.jwk_conversion_report).toMatchObject({
      coordinate_space: "paper_millimeters", scale_denominator: 50,
      source_entity_indices: [0, 1, 2, 3, 4, 5, 6, 7],
    });
    expect(dxf.entities).toEqual(readDxfDocument(sample()).entities);
    expect(dxf.entities).toEqual(readDxfDocument(sample("m025.jwk"), { explodeInserts: true }).entities);
    expect(dxf.entities[4]).toMatchObject({ type: "ELLIPSE", minor_ratio: 0.5 });
    expect(dxf.entities[7]).toMatchObject({ type: "TEXT", rotation: 90 });
    expect(readDxfString(bytes)).toContain("$INSUNITS\n 70\n4\n");
    expect(readDxfString(bytes, { targetVersion: "AC1024" })).toContain("AC1024");
  });

  it("retains external bitmap references in the source and reports omissions", () => {
    const bytes = sample("imag.jwk");
    expect(readJwkDocument(bytes).entities[2]).toMatchObject({ content: expect.stringMatching(/^\^@BM/) });
    const dxf = readDxfDocument(bytes);
    expect(dxf.unsupported_entities).toEqual(["IMAGE_REFERENCE"]);
    expect(dxf.jwk_conversion_report?.omitted_image_references).toBe(1);
    expect(dxf.jwk_conversion_report?.source_entity_indices).toEqual([0, 1]);
    expect(readDxfString(bytes)).not.toContain("symbol.bmp");
  });

  it("honors view bounds, recognizes both pool bases and reports a tail", () => {
    const bytes = sample();
    const buf = new Uint8Array(bytes.length + 22);
    buf.set(bytes, 7);
    const view = new DataView(buf.buffer, 7, bytes.length);
    expect(readJwkDocument(view)).toEqual(readJwkDocument(bytes));
    expect(readJwkDocument(buf.subarray(7, 7 + bytes.length))).toEqual(readJwkDocument(bytes));
    view.setUint32(558, 0, true);
    view.setUint32(582, 8, true);
    expect(readJwkDocument(view).reference_base).toBe(0);
    const tail = buf.subarray(7);
    const doc = readJwkDocument(tail);
    expect(doc.trailing_data).toEqual({ byte_offset: bytes.length, byte_length: 15 });
    expect(doc.diagnostics[0]).toMatchObject({ code: "JWK_TRAILING_DATA", details: doc.trailing_data });
    expect(readDxfDocument(tail).jwk_conversion_report?.diagnostics).toEqual(doc.diagnostics);
    expect(readDxfDocument(tail).entities).toEqual(readDxfDocument(bytes).entities);
    view.setUint32(582, 7, true);
    expect(() => readJwkDocument(view)).toThrow(/reference/);
  });

  it("validates the signature, declarations, finite coordinates and text bounds", () => {
    const data = sample();
    expect(detectFileFormat(Buffer.from('{"kty":"EC"}'))).toBeNull();
    expect(isJwkFile(data.subarray(0, 12))).toBe(true);
    for (const length of [0, 12, 399, 400, 530, data.length - 1]) {
      for (const read of [readJwkDocument, readCadDocument, readDxfDocument, readDxfString]) {
        expect(() => read(data.subarray(0, length))).toThrow();
      }
    }
    expect(() => readDxfString(data, { textEmScale: 1e-310 })).toThrow(/text height/);
    const bad = Buffer.from(data);
    bad.writeFloatLE(NaN, 400);
    expect(() => readJwkDocument(bad)).toThrow(/byte 400/);
    const huge = Buffer.from(data);
    huge.write("99999999,2,1,2,", 200);
    expect(() => readJwkHeader(huge)).toThrow(/limit/);
    data[603] = 1;
    expect(() => readDxfDocument(data)).toThrow(/NUL/);
  });
});
