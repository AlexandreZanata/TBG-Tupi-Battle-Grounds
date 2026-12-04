# Native performance comparison

Paired conditions. Values are medians across runs.

Scenario `city-night` at 1920x1080 on High.
Baseline has 3 run(s) and candidate has 3 run(s).

| Metric | Baseline median (min–max) | Candidate median (min–max) | Delta |
| --- | ---: | ---: | ---: |
| 0.1% low FPS | 46.23 (18.90–47.80) | 40.06 (35.67–49.66) | -6.17 |
| 1% low FPS | 58.41 (38.08–60.21) | 56.99 (56.51–60.42) | -1.42 |
| ECS entities | 8,131.00 (8,131.00–8,131.00) | 8,156.00 (8,156.00–8,156.00) | +25.00 |
| Frame time p50 (ms) | 6.52 (6.46–8.84) | 7.87 (6.64–8.51) | +1.35 |
| Frame time p95 (ms) | 10.78 (9.31–13.28) | 11.35 (11.21–12.28) | +0.57 |
| Frame time p99 (ms) | 14.12 (13.15–19.52) | 14.58 (14.49–14.74) | +0.46 |
| Frame time p99.9 (ms) | 20.90 (20.11–34.69) | 20.84 (18.97–20.91) | -0.06 |
| GPU image descriptor bytes | 1,553,657,844.00 (1,553,657,844.00–1,553,657,844.00) | 1,513,112,988.00 (1,513,112,988.00–1,513,112,988.00) | -40,544,856.00 |
| Material instances | 367.00 (365.00–367.00) | 365.00 (364.00–366.00) | -2.00 |
| Mean FPS | 141.27 (107.88–146.27) | 121.94 (113.60–137.25) | -19.33 |
| Mesh entities | 5,228.00 (5,228.00–5,228.00) | 5,228.00 (5,228.00–5,228.00) | +0.00 |
