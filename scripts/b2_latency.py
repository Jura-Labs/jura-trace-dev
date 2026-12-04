"""Time the two B2 encoders (fp16 ONNX) on this machine. Temporary, for the
v1.3.0 Windows and Linux latency check; synthetic input, no images."""
import platform, statistics, sys, time
import numpy as np
import onnxruntime as ort

so = ort.SessionOptions()
so.intra_op_num_threads = 4
for name, size in (("pe-core-b16-224-features-fp16.onnx", 224), ("commfor-vits16-384-features-fp16.onnx", 384)):
    s = ort.InferenceSession(f"{sys.argv[1]}/{name}", so, providers=["CPUExecutionProvider"])
    inp = s.get_inputs()[0]
    x = np.random.default_rng(0).standard_normal((1, 3, size, size)).astype(np.float32 if "float)" in inp.type and "16" not in inp.type else np.float16)
    for _ in range(3):
        s.run(None, {inp.name: x})
    t = []
    for _ in range(30):
        a = time.perf_counter(); s.run(None, {inp.name: x}); t.append((time.perf_counter() - a) * 1000)
    print(f"{platform.system()} {platform.machine()} {name}: median {statistics.median(t):.0f} ms, p90 {sorted(t)[26]:.0f} ms")
