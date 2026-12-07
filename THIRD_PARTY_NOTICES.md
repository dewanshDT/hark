# Third-party notices

Hark's own source code is MIT licensed (see [LICENSE](LICENSE)). It bundles or links the components below. None is
proprietary. Complete, current lists come from `Cargo.lock` (`cargo metadata`) and `app/pubspec.lock`.

## Slint (GPL-3.0-only)

The `hark-agent` binary links [Slint](https://slint.dev) (crates `slint`, `slint-build`, `i-slint-*`, version 1.x).
Slint is offered under `GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0`.
**Hark uses Slint under GPL-3.0-only.**

- Windows and Linux builds include Slint and are distributed under GPLv3 as a combined work; the source is MIT.
- On macOS the caption overlay is drawn with Core Animation and Slint's UI is not compiled in, but the Slint runtime
  crates (timers and event-loop glue) are still linked into `hark-agent`, so the same statement applies to it.
- The Settings app (`hark_settings.exe`, `Hark.app` Flutter UI), `hark-worker` and `hark-rs` do not link Slint.

The full corresponding source is this repository. GPLv3 text: <https://www.gnu.org/licenses/gpl-3.0.html>.

## Inference and runtime libraries

| Component | License | Used for |
|---|---|---|
| [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) | Apache-2.0 | Speech engines (static libraries) |
| [ONNX Runtime](https://github.com/microsoft/onnxruntime) | MIT | Runs the speech models (via sherpa-onnx) |
| [llama.cpp](https://github.com/ggml-org/llama.cpp) via `llama-cpp-2` | MIT | Optional local clean-up model |
| [Flutter](https://flutter.dev) engine and framework | BSD-3-Clause | Settings app |
| [Cargokit](https://github.com/irondash/cargokit) (`app/rust_builder/cargokit`, with its own LICENSE) | MIT | Builds the Rust library inside the Flutter build |
| [flutter_rust_bridge](https://github.com/fzyzcjy/flutter_rust_bridge), `allo-isolate` | MIT, Apache-2.0 | Dart to Rust FFI |
| [tray-icon](https://github.com/tauri-apps/tray-icon), `winit`, `windows`, `objc2`, `tiny-skia` | MIT or Apache-2.0 (or both) | Tray, windows, drawing |

## Fonts

Inter (Medium, Regular, SemiBold), Copyright The Inter Project Authors, SIL Open Font License 1.1. Licence texts:
`app/assets/fonts/Inter-LICENSE.txt` and `crates/hark-overlay/assets/fonts/Inter-OFL.txt`.

## Dart packages (app/pubspec.lock)

Direct: `flutter_riverpod` / `riverpod` (MIT), `go_router` (BSD-3-Clause), `flutter_svg` and `vector_graphics*` (MIT /
BSD-3-Clause), `flutter_rust_bridge` (MIT), `ffi` (BSD-3-Clause). Transitive packages are all from the Flutter
ecosystem under BSD-3-Clause, MIT or Apache-2.0.

## Rust crates

All crates in `Cargo.lock` carry permissive licenses (MIT, Apache-2.0, BSD, ISC, Zlib, CC0, Unicode) apart from:

- Slint, above (GPL-3.0-only elected).
- `option-ext` 0.2.0: MPL-2.0 (file-level copyleft; used unmodified).
- `r-efi`: `MIT OR Apache-2.0 OR LGPL-2.1-or-later`; Hark uses it under MIT or Apache-2.0.
- `allo-isolate` 0.1.27: Apache-2.0 (its `LICENSE` file; the manifest uses `license-file`).

## Models (downloaded by the user, not bundled)

Speech and clean-up models are fetched from Hugging Face or GitHub only when the user picks them, and keep their own
licenses (for example Whisper: MIT, Moonshine: MIT, with the non-commercial Moonshine Community License for some
languages, Qwen3: Apache-2.0, Gemma: Gemma terms). They are not part of Hark's installers.

## Design assets

The Hark icon and wordmark in `assets/` are part of this repository and covered by the MIT license.
