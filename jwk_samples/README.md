# JWK test symbols

These are original test drawings for this project, distributed under the
repository's MIT license. `native/` contains JWK symbols registered in
Jw_cad 10.02.1. `converted/` contains the matching JWS files produced by the
same application using its batch conversion command. These small pairs let
the Rust tests compare the reader with a native conversion on any platform.

[manifest.json](manifest.json) records input names, registration points, file
hashes and the native application environment. At the repository root, run
`python scripts/jwk/make_inputs.py <new-directory>` with a built ezjww to
regenerate the six JWK-specific JWW inputs. The other inputs are in
[the JWS fixture set](../jws_samples/inputs/). To regenerate a pair, open the
named JWW, register the drawing as a JWK at the recorded point, then batch
convert that JWK to JWS using the settings recorded in the manifest.

| Case | What varies |
| --- | --- |
| `b01`, `b02` | The same lines and circle registered at two different points |
| `m01`, `m50`, `m025` | Mixed layers and geometry, CP932 and vertical text at three saved scales |
| `g50` | Two layer groups with different drawing scales |
| `font` | A changed font produces the same JWK bytes as `m01` |
| `shp` | Circle, tilted ellipse and tilted arc crossing zero degrees |
| `free` | Free-size text and a character lost during native CP932 export |
| `geom`, `blks` | Native registration of additional geometry and block contents |
| `imag` | An image placement string without the referenced bitmap |

See [JWK support](../docs/JWK_FORMAT.md) for the public contract.
