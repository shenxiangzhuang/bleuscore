# bleuscore Web Page & Live WASM Demo

Static interactive showcase for [`bleuscore`](https://github.com/shenxiangzhuang/bleuscore): live WebAssembly BLEU playground, core optimization walkthrough, and real WMT corpus benchmarks.

- **Live site**: https://shenxiangzhuang.github.io/bleuscore/
- **Zero JS bundler / zero npm dependencies**: built directly with `wasm-pack --target web` and native ES modules.

## Local Preview

```bash
# 1. Build the WebAssembly package into webapp/pkg
RUSTFLAGS='--cfg getrandom_backend="wasm_js"' \
  wasm-pack build bindings/js --target web --release --out-dir ../../webapp/pkg

# 2. Copy the benchmark chart into webapp/
cp benchmark/bench.png webapp/bench.png

# 3. Serve statically
python3 -m http.server 8080 --directory webapp
```

Then open http://localhost:8080.

## Deployment

Pushes to `master` automatically build `bindings/js` with `wasm-pack` and deploy `webapp/` to GitHub Pages via [`.github/workflows/deploy.yml`](../.github/workflows/deploy.yml).
