import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

// Compare the complete raw document, including CP932 bytes, with the
// independently built Python extension. Check both serialized DXF versions.
export function checkJwkParity({ root, api, python }) {
  const samples = resolve(root, "jwk_samples");
  const { cases } = JSON.parse(readFileSync(resolve(samples, "manifest.json"), "utf8"));
  assert.equal(cases.length, 12);
  const paths = cases.map(({ name }) => resolve(samples, "native", name + ".jwk"));
  const py = String.raw`
import ezjww, hashlib, json, sys
results = []
for path in json.loads(sys.argv[1]):
    results.append({
        "cad": ezjww.read_cad_document(path),
        "dxf": ezjww.read_dxf_document(path),
        "hashes": [hashlib.sha256(ezjww.read_dxf_string(path, target_version=v).encode()).hexdigest()
                   for v in ("AC1015", "AC1024")],
    })
print(json.dumps(results, ensure_ascii=True, allow_nan=False))
`;
  const expected = JSON.parse(execFileSync(python, ["-c", py, JSON.stringify(paths)], {
    encoding: "utf8", maxBuffer: 8 * 1024 * 1024,
  }));
  const sha = data => createHash("sha256").update(data).digest("hex");
  for (const [i, path] of paths.entries()) {
    const input = readFileSync(path);
    assert.equal(sha(input), cases[i].jwk_sha256);
    const cad = api.readCadDocument(input);
    assert.deepEqual(cad, { format: "jwk", document: api.readJwkDocument(input) });
    assert.deepEqual(cad, expected[i].cad, path);
    assert.deepEqual(api.readDxfDocument(input), expected[i].dxf, path);
    const hashes = ["AC1015", "AC1024"].map(targetVersion =>
      sha(api.readDxfString(input, { targetVersion })));
    assert.deepEqual(hashes, expected[i].hashes, path);
  }
  return { inputs: paths.length, dxf_hashes: paths.length * 2 };
}
