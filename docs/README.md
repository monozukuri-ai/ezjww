# ezjww documentation

`ezjww` provides Python and TypeScript APIs for reading JWW and supported JWC
drawings and JWS and JWK symbols, creating JWW drawings, and exporting DXF.

| Guide | Use it to |
| --- | --- |
| [Getting started](../README.md) | Install the package, read a drawing, convert files, and render previews |
| [API reference](JWC_API.md) | Choose a reader and understand source data, DXF results, and errors |
| [JWC support and limits](JWC_FORMAT.md) | Check supported geometry, coordinate systems, and rendering defaults |
| [JWK registered symbols](JWK_FORMAT.md) | Read DOS-format symbols and convert local model coordinates to paper millimeters |
| [JWS registered symbols](JWS_FORMAT.md) | Read symbol headers and geometry, with explicit coordinate and image limits |
| [Diagnostics](DIAGNOSTICS.md) | Handle stable issue codes and decoding warnings |
| [Windows installation and code signing policy](WINDOWS_SIGNING.md) | Identify a blocked native extension and check its publisher |
| [JWW signature](JWW_SIGNATURE.md) | Detect the JWW binary prefix |
| [JWW writing (Python/TypeScript/Rust)](JWW_WRITE.md) | Generate version-700 drawings with basic geometry, text and layer settings |
| [JWW native compatibility](JWW_COMPATIBILITY.md) | Check the recorded native matrix, memo/text changes, display evidence and Windows verification limits |
| [Migrating to 0.4](MIGRATING_0_4.md) | Update `new()` and DXF `saveas()` call sites |
| [Release preparation](RELEASING.md) | Qualify wheel/sdist/npm artifacts and publish the tested archives |
| [TypeScript package](../packages/ezjww/README.md) | Read, create and convert byte buffers in Node.js |
| [Browser example](../packages/ezjww/examples/browser/README.md) | Preview and convert local files, or generate a JWW example with WebAssembly |

Documentation in a repository checkout describes that checkout. For an installed
release, consult the corresponding release tag, especially when using newly
added formats or API options.
