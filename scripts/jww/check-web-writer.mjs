// Exercise the generated web-target glue in Node. Browser UI checks are separate.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = new URL("../../", import.meta.url);
const wasmDir = new URL("packages/ezjww/examples/browser/src/wasm/", root);
const source = readFileSync(new URL("ezjww_wasm.js", wasmDir));
// The generated ESM is self-contained; an explicit module avoids its URL-based
// fetch path and importing it as CommonJS from the Node-target npm package.
const web = await import(`data:text/javascript;base64,${source.toString("base64")}`);
web.initSync({ module: readFileSync(new URL("ezjww_wasm_bg.wasm", wasmDir)) });

const symbol = readFileSync(new URL("jwk_samples/native/m50.jwk", root));
assert.equal(web.detectFileFormat(symbol), "jwk");
assert.equal(web.isJwkFile(symbol), true);
const jwk = web.readJwkDocument(symbol);
assert.deepEqual(web.readCadDocument(symbol), { format: "jwk", document: jwk });
assert.equal(web.readJwkHeader(symbol).scale_denominator, 50);
assert.equal(jwk.entities[6].content, "配管A12");
assert.equal(web.readDxfDocument(symbol, false, 32).entities[0].x2, 30);
assert.ok(web.readDxfString(symbol, false, 32).includes("AC1015"));

const doc = web.newJwwDocument();
const fixture = name => readFileSync(new URL(`jww_samples/writer/${name}.jww`, root));
assert.deepEqual(Buffer.from(web.toJwwBytes(doc)), fixture("empty"));
const basic = fixture("basic/basic");
doc.entities = web.readDocument(basic).entities;
assert.deepEqual(Buffer.from(web.toJwwBytes(doc)), basic);
assert.equal(web.readDxfDocument(web.toJwwBytes(doc), false, 32).entities.length, 6);
doc.entities[0].base.pen_style = 257;
assert.throws(() => web.toJwwBytes(doc), e => String(e).includes("base.pen_style"));
assert.throws(() => web.toJwwBytes(web.readDocument(basic)), e => String(e).includes("document"));
const extended = web.newJwwDocument();
extended.entities = [structuredClone(web.readDocument(basic).entities[0])];
extended.entities[0].color = 0x1256AB;
extended.entities[0].base.pen_style = 47;
const parsed = web.readDocument(web.toJwwBytes(extended));
assert.equal(parsed.entities[0].base.pen_style, 47);
assert.equal(parsed.header.palette.extended_colors[17], 0x1256AB);
const conversion = web.toWriteDocument(parsed, false);
assert.ok(conversion.document);
assert.deepEqual(web.readDocument(web.toJwwBytes(conversion.document)).entities, parsed.entities);
console.log(`Web-target WASM symbol reader and writer smoke passed: ${fileURLToPath(wasmDir)}`);
