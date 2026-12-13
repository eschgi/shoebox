# The image embedder

`image-embedder.tflite` is Google's MediaPipe Image Embedder, *MobileNet-V3 small* (float32), under the Apache License
2.0 (`image-embedder-LICENSE.txt`; the model's own metadata names it). Shoebox.exe holds it (`include_bytes!` in
`core/src/duplicates/embedding.rs`) and runs it with tract, on the CPU, to find photos and videos that look alike
(`docs/architecture.md`, *Duplicates*). Nothing is downloaded when Shoebox runs.

- Source: <https://storage.googleapis.com/mediapipe-models/image_embedder/mobilenet_v3_small/float32/latest/mobilenet_v3_small.tflite>,
  model card: <https://ai.google.dev/edge/mediapipe/solutions/vision/image_embedder>
- SHA-256: `bbbb4c51a55a53905af1daec995ca1aae355046f8839bb8c9f5ce9271394bc40` (4,117,670 bytes)
- In: 1 × 224 × 224 × 3, RGB from 0 to 1. Out: 1 × 1024, compared by their cosine.

A new model is a new `MODEL` number in `embedding.rs`: what the old one found is computed again.
