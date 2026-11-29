# Benchmark report — `20261128-q049-default` (quadloom)

Generated 2026-11-28 07:37. 70 cases: **1** error, **69** ok. Pure-quad results: 69/69.

## Summary (medians over completed cases)

| Metric | Value |
|---|---|
| Mean scaled Jacobian (primary) | 0.9553 |
| Singularities / 1k quads (primary) | 9.75 |
| Min scaled Jacobian (guard) | -0.0000 |
| Mean distance, % diag (guard) | 0.0185 |
| Hausdorff, % diag | 0.297 |
| Mean angle deviation, deg (guard) | 9.87 |
| Tool time, s | 3.20 |

## Cases

| Case | Status | Time s | Faces in | Quads out | Pure | Sing/1k | SJ mean | SJ min | Dist % | Hausdorff % |
|---|---|---|---|---|---|---|---|---|---|---|
| common3d/alligator | ok | 1.9 | 5981 | 8500 | yes | 6.0 | 0.969 | 0.198 | 0.0002 | 0.068 |
| common3d/armadillo | ok | 19.1 | 99976 | 19871 | yes | 17.8 | 0.939 | -0.174 | 0.0367 | 0.396 |
| common3d/beetle | ok | 2.0 | 2053 | 14420 | yes | 15.7 | 0.912 | -0.156 | 0.0180 | 0.554 |
| common3d/cheburashka | ok | 3.6 | 13334 | 9524 | yes | 9.4 | 0.964 | -1.000 | 0.0315 | 0.243 |
| common3d/cow | ok | 7.4 | 5804 | 13243 | yes | 19.6 | 0.911 | -0.203 | 0.0193 | 0.429 |
| common3d/fandisk | ok | 2.1 | 12946 | 7348 | yes | 4.4 | 0.983 | 0.304 | 0.0050 | 0.195 |
| common3d/homer | ok | 2.6 | 12000 | 11022 | yes | 12.2 | 0.967 | 0.079 | 0.0573 | 0.443 |
| common3d/igea | ok | 15.1 | 268686 | 13034 | yes | 10.4 | 0.954 | -1.000 | 0.0320 | 0.400 |
| common3d/max-planck | ok | 6.4 | 99991 | 10054 | yes | 5.9 | 0.971 | -0.000 | 0.0344 | 0.304 |
| common3d/rocker-arm | ok | 3.5 | 20088 | 11744 | yes | 5.5 | 0.963 | 0.147 | 0.0342 | 0.356 |
| common3d/stanford-bunny | ok | 8.8 | 69451 | 13628 | yes | 15.6 | 0.947 | -1.000 | 0.0315 | 0.348 |
| common3d/suzanne | ok | 1.8 | 500 | 11198 | yes | 18.4 | 0.946 | 0.153 | 0.0607 | 1.430 |
| common3d/teapot | ok | 1.2 | 6320 | 10608 | yes | 2.6 | 0.992 | 0.326 | 0.0199 | 0.346 |
| common3d/woody | ok | 1.7 | 1267 | 9716 | yes | 1.9 | 0.971 | 0.608 | 0.0001 | 0.088 |
| crane/blub | ok | 1.7 | 14208 | 10664 | yes | 6.0 | 0.949 | 0.059 | 0.0199 | 0.366 |
| crane/bob | ok | 1.5 | 10688 | 7408 | yes | 2.2 | 0.973 | 0.597 | 0.0211 | 0.438 |
| crane/crumpleddevelopable | ok | 2.8 | 512 | 9676 | yes | 4.9 | 0.925 | 0.018 | 0.0131 | 0.530 |
| crane/ogre | ok | 3.4 | 39856 | 12754 | yes | 12.9 | 0.947 | -1.000 | 0.0350 | 0.424 |
| crane/oloid | ok | 4.0 | 8192 | 9772 | yes | 1.0 | 0.933 | 0.610 | 0.0073 | 0.038 |
| crane/pig | ok | 8.8 | 11392 | 11734 | yes | 14.1 | 0.935 | -0.013 | 0.0281 | 0.417 |
| crane/spot | ok | 1.8 | 5856 | 9848 | yes | 9.7 | 0.969 | 0.320 | 0.0205 | 0.322 |
| khronos/ABeautifulGame | error | — | 1498828 | — | — | — | — | — | — | — |
| khronos/AntiqueCamera | ok | 20.7 | 20066 | 82391 | yes | 27.7 | 0.900 | -1.000 | 0.0060 | 0.228 |
| khronos/Avocado | ok | 2.1 | 682 | 10341 | yes | 1.4 | 0.984 | 0.631 | 0.0084 | 0.221 |
| khronos/BarramundiFish | ok | 4.9 | 3864 | 13102 | yes | 13.4 | 0.895 | -1.000 | 0.0124 | 0.266 |
| khronos/BoomBox | ok | 2.6 | 6036 | 12663 | yes | 6.8 | 0.970 | 0.172 | 0.0161 | 0.228 |
| khronos/BrainStem | ok | 13.0 | 61666 | 84585 | yes | 70.0 | 0.926 | -1.000 | 0.0123 | 0.259 |
| khronos/CesiumMan | ok | 1.8 | 4672 | 8900 | yes | 7.6 | 0.968 | -0.000 | 0.0105 | 0.218 |
| khronos/CesiumMilkTruck | ok | 2.9 | 3624 | 16908 | yes | 19.4 | 0.940 | -0.443 | 0.0273 | 0.552 |
| khronos/ChronographWatch | ok | 49.0 | 100002 | 105298 | yes | 72.0 | 0.785 | -1.000 | 0.0185 | 0.709 |
| khronos/CommercialRefrigerator | ok | 14.1 | 208679 | 105269 | yes | 12.1 | 0.965 | -1.000 | 0.0270 | 0.203 |
| khronos/Corset | ok | 4.0 | 18324 | 32657 | yes | 21.3 | 0.934 | -1.000 | 0.0087 | 0.314 |
| khronos/DamagedHelmet | ok | 3.0 | 15452 | 34704 | yes | 21.2 | 0.937 | -0.041 | 0.0188 | 0.672 |
| khronos/DragonAttenuation | ok | 53.6 | 134995 | 44071 | yes | 95.5 | 0.805 | -1.000 | 0.0206 | 0.290 |
| khronos/Duck | ok | 2.5 | 4212 | 9440 | yes | 6.5 | 0.977 | 0.199 | 0.0212 | 0.306 |
| khronos/Fox | ok | 1.5 | 576 | 10182 | yes | 9.6 | 0.940 | -0.000 | 0.0098 | 0.267 |
| khronos/GlamVelvetSofa | ok | 13.2 | 4196 | 13249 | yes | 7.8 | 0.940 | -0.022 | 0.0160 | 0.321 |
| khronos/Lantern | ok | 1.3 | 5394 | 14708 | yes | 14.0 | 0.982 | 0.000 | 0.0094 | 0.265 |
| khronos/MaterialsVariantsShoe | ok | 3.4 | 22700 | 21215 | yes | 3.8 | 0.942 | -0.171 | 0.0212 | 0.393 |
| khronos/SciFiHelmet | ok | 15.4 | 23358 | 38210 | yes | 36.1 | 0.888 | -1.000 | 0.0283 | 0.497 |
| khronos/SheenChair | ok | 8.7 | 39936 | 28870 | yes | 11.6 | 0.975 | -0.007 | 0.0317 | 0.360 |
| khronos/SheenCloth | ok | 6.9 | 115200 | 13821 | yes | 0.1 | 0.978 | 0.064 | 0.0346 | 0.372 |
| khronos/SpecularSilkPouf | ok | 46.2 | 81280 | 94252 | yes | 19.9 | 0.792 | -1.000 | 0.0126 | 0.377 |
| khronos/SunglassesKhronos | ok | 2.6 | 13396 | 24829 | yes | 14.4 | 0.928 | -1.000 | 0.0082 | 0.145 |
| khronos/ToyCar | ok | 13.2 | 108936 | 53254 | yes | 43.5 | 0.902 | -1.000 | 0.0204 | 0.481 |
| khronos/TrafficCone | ok | 1.6 | 17224 | 25516 | yes | 1.6 | 0.970 | 0.151 | 0.0119 | 0.163 |
| khronos/WaterBottle | ok | 0.8 | 4510 | 13528 | yes | 1.8 | 0.987 | 0.163 | 0.0168 | 0.210 |
| thingi10k/105762 | ok | 10.5 | 30572 | 30813 | yes | 6.4 | 0.931 | 0.160 | 0.0091 | 0.652 |
| thingi10k/124040 | ok | 2.2 | 7384 | 10802 | yes | 6.1 | 0.955 | 0.382 | 0.0111 | 0.181 |
| thingi10k/1458674 | ok | 2.4 | 4438 | 14734 | yes | 18.2 | 0.971 | 0.155 | 0.0144 | 0.297 |
| thingi10k/1492345 | ok | 1.2 | 10424 | 14084 | yes | 3.4 | 0.984 | 0.295 | 0.0206 | 0.253 |
| thingi10k/1505036 | ok | 4.7 | 4410 | 13390 | yes | 29.4 | 0.958 | -0.000 | 0.0080 | 0.354 |
| thingi10k/1514900 | ok | 44.3 | 7066 | 125691 | yes | 3.5 | 0.928 | -1.000 | 0.0033 | 0.181 |
| thingi10k/1706457 | ok | 1.1 | 17748 | 11436 | yes | 3.8 | 0.977 | 0.535 | 0.0354 | 0.463 |
| thingi10k/250397 | ok | 3.9 | 3424 | 42328 | yes | 0.2 | 0.999 | 0.380 | 0.0083 | 0.192 |
| thingi10k/271869 | ok | 14.9 | 6648 | 38166 | yes | 23.1 | 0.879 | -1.000 | 0.0056 | 0.289 |
| thingi10k/37883 | ok | 1.8 | 3302 | 11580 | yes | 16.9 | 0.961 | -0.042 | 0.0124 | 0.281 |
| thingi10k/40994 | ok | 1.4 | 34984 | 9634 | yes | 4.8 | 0.975 | 0.203 | 0.0249 | 0.297 |
| thingi10k/472206 | ok | 1.1 | 32912 | 11440 | yes | 3.5 | 0.995 | 0.336 | 0.0229 | 0.299 |
| thingi10k/49382 | ok | 0.8 | 9190 | 8720 | yes | 0.9 | 0.994 | 0.799 | 0.0289 | 0.103 |
| thingi10k/62287 | ok | 3.4 | 3368 | 12464 | yes | 13.4 | 0.970 | -0.440 | 0.0138 | 0.291 |
| thingi10k/650187 | ok | 33.4 | 25400 | 103896 | yes | 0.0 | 0.971 | -0.012 | 0.0018 | 0.070 |
| thingi10k/71712 | ok | 3.2 | 4488 | 32304 | yes | 12.0 | 0.976 | 0.237 | 0.0021 | 0.245 |
| thingi10k/75117 | ok | 1.2 | 9094 | 9176 | yes | 4.8 | 0.970 | 0.276 | 0.0128 | 0.566 |
| thingi10k/756803 | ok | 14.1 | 13584 | 86888 | yes | 90.4 | 0.844 | -1.000 | 0.0076 | 0.277 |
| thingi10k/87355 | ok | 8.3 | 22752 | 13272 | yes | 11.4 | 0.938 | -0.198 | 0.0277 | 0.406 |
| thingi10k/906891 | ok | 1.8 | 41300 | 16256 | yes | 30.9 | 0.951 | 0.174 | 0.0241 | 0.212 |
| thingi10k/94990 | ok | 1.3 | 27200 | 10702 | yes | 4.9 | 0.988 | 0.319 | 0.0222 | 0.266 |
| thingi10k/97730 | ok | 0.9 | 3110 | 8628 | yes | 2.8 | 0.951 | 0.373 | 0.0220 | 0.265 |
| thingi10k/99836 | ok | 5.2 | 3136 | 12895 | yes | 28.3 | 0.935 | 0.000 | 0.0092 | 0.222 |

## Failures

- **khronos/ABeautifulGame** — error: MemoryError: not enough available memory to copy/build this mesh; reduce its size
