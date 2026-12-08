import init, { compute_score } from './pkg/bleuscore_js.js';

const PRESETS = {
    wmt: [
        {
            prediction: 'The central bank kept interest rates unchanged after inflation slowed in March.',
            references: [
                'The central bank held interest rates steady as inflation cooled in March.',
            ],
        },
        {
            prediction: 'Engineers reported that the new solar array reached peak output ahead of schedule.',
            references: [
                'Engineers said the new solar farm reached maximum output ahead of schedule.',
            ],
        },
    ],
    quickstart: [
        {
            prediction: 'hello there general kenobi',
            references: ['hello there general kenobi', 'hello there !'],
        },
        {
            prediction: 'foo bar foobar',
            references: ['foo bar foobar'],
        },
    ],
    multiref: [
        {
            prediction: 'the quick brown fox jumps over the dog',
            references: [
                'the quick brown fox jumps over the lazy sleeping dog in the park',
                'quick fox jumps',
            ],
        },
        {
            prediction: 'fast rust metrics evaluate translations accurately',
            references: [
                'fast rust evaluation metrics score machine translation outputs accurately at scale',
                'fast metrics',
            ],
        },
    ],
    entities: [
        {
            prediction: '&quot;Hello&quot; &amp; welcome — version 3.14-rc1 is live!<skipped>',
            references: ['"Hello" & welcome — version 3.14-rc1 is live!'],
        },
    ],
};

let wasmReady = false;
let refLenMethod = 'shortest';

const els = {
    preset: document.getElementById('preset-select'),
    maxOrder: document.getElementById('max-order'),
    smooth: document.getElementById('smooth-toggle'),
    refButtons: document.querySelectorAll('.seg-btn[data-ref-method]'),
    status: document.getElementById('wasm-status'),
    pairsList: document.getElementById('pairs-list'),
    addPairBtn: document.getElementById('add-pair-btn'),
    bleuScore: document.getElementById('bleu-score'),
    bleuPct: document.getElementById('bleu-pct'),
    latencyBadge: document.getElementById('latency-badge'),
    statBp: document.getElementById('stat-bp'),
    statRatio: document.getElementById('stat-ratio'),
    statHypLen: document.getElementById('stat-hyp-len'),
    statRefLen: document.getElementById('stat-ref-len'),
    precisionsList: document.getElementById('precisions-list'),
    errorBanner: document.getElementById('error-banner'),
    tabButtons: document.querySelectorAll('.tab-btn[data-lang]'),
    codeBlocks: document.querySelectorAll('.code-block[data-code]'),
    copyCodeBtn: document.getElementById('copy-code-btn'),
    benchImg: document.getElementById('bench-img'),
    lightbox: document.getElementById('lightbox'),
};

function createRefRow(refsContainer, text = '') {
    const row = document.createElement('div');
    row.className = 'ref-row';

    const textarea = document.createElement('textarea');
    textarea.className = 'field-input';
    textarea.rows = 1;
    textarea.placeholder = 'Reference translation…';
    textarea.value = text;
    textarea.addEventListener('input', recompute);

    const removeBtn = document.createElement('button');
    removeBtn.type = 'button';
    removeBtn.className = 'text-btn subtle';
    removeBtn.title = 'Remove reference';
    removeBtn.textContent = '×';
    removeBtn.addEventListener('click', () => {
        if (refsContainer.children.length > 1) {
            row.remove();
            recompute();
        }
    });

    row.append(textarea, removeBtn);
    refsContainer.appendChild(row);
}

function renumberPairs() {
    Array.from(els.pairsList.children).forEach((box, idx) => {
        const label = box.querySelector('.pair-index');
        if (label) label.textContent = `Pair #${idx + 1}`;
    });
}

function addPair(prediction = '', references = ['']) {
    const box = document.createElement('div');
    box.className = 'pair-box';

    const top = document.createElement('div');
    top.className = 'pair-top';

    const index = document.createElement('span');
    index.className = 'pair-index';

    const removePairBtn = document.createElement('button');
    removePairBtn.type = 'button';
    removePairBtn.className = 'text-btn subtle';
    removePairBtn.textContent = 'Remove';
    removePairBtn.addEventListener('click', () => {
        if (els.pairsList.children.length > 1) {
            box.remove();
            renumberPairs();
            recompute();
        }
    });
    top.append(index, removePairBtn);

    const predLabel = document.createElement('label');
    predLabel.className = 'field-label';
    predLabel.textContent = 'Prediction';

    const predInput = document.createElement('textarea');
    predInput.className = 'field-input';
    predInput.rows = 2;
    predInput.dataset.role = 'prediction';
    predInput.placeholder = 'Candidate translation…';
    predInput.value = prediction;
    predInput.addEventListener('input', recompute);

    const refsHead = document.createElement('div');
    refsHead.className = 'refs-head';

    const refsLabel = document.createElement('span');
    refsLabel.className = 'field-label';
    refsLabel.style.marginBottom = '0';
    refsLabel.textContent = 'References';

    const addRefBtn = document.createElement('button');
    addRefBtn.type = 'button';
    addRefBtn.className = 'text-btn';
    addRefBtn.textContent = '+ Ref';

    const refsList = document.createElement('div');
    refsList.className = 'refs-list';
    addRefBtn.addEventListener('click', () => {
        createRefRow(refsList, '');
        recompute();
    });

    refsHead.append(refsLabel, addRefBtn);

    const refItems = references.length > 0 ? references : [''];
    refItems.forEach((ref) => createRefRow(refsList, ref));

    box.append(top, predLabel, predInput, refsHead, refsList);
    els.pairsList.appendChild(box);
    renumberPairs();
}

function loadPreset(key) {
    const pairs = PRESETS[key] || PRESETS.wmt;
    els.pairsList.innerHTML = '';
    pairs.forEach((p) => addPair(p.prediction, p.references));
    recompute();
}

function collectCorpus() {
    const predictions = [];
    const references = [];
    for (const box of els.pairsList.children) {
        const pred = box.querySelector('[data-role="prediction"]').value.trim();
        const refs = Array.from(box.querySelectorAll('.ref-row textarea'))
            .map((el) => el.value.trim())
            .filter(Boolean);
        if (!pred && refs.length === 0) continue;
        if (!pred) throw new Error('Every pair needs a non-empty prediction.');
        if (refs.length === 0) throw new Error('Every pair needs at least one non-empty reference.');
        predictions.push(pred);
        references.push(refs);
    }
    if (predictions.length === 0) {
        throw new Error('Enter at least one prediction and reference.');
    }
    return { predictions, references };
}

function formatWasmDuration(ms) {
    if (ms < 0.1) return '< 0.1 ms';
    if (ms < 1) return `${(ms * 1000).toFixed(0)} µs`;
    return `${ms.toFixed(2)} ms`;
}

function renderResult(res, elapsedMs) {
    els.errorBanner.hidden = true;
    els.bleuScore.textContent = res.bleu.toFixed(4);
    els.bleuPct.textContent = `(${(res.bleu * 100).toFixed(2)} BLEU)`;
    els.latencyBadge.textContent = `WASM · ${formatWasmDuration(elapsedMs)}`;
    els.statBp.textContent = res.brevity_penalty.toFixed(4);
    els.statRatio.textContent = res.length_ratio.toFixed(4);
    els.statHypLen.textContent = String(res.translation_length);
    els.statRefLen.textContent = String(res.reference_length);

    els.precisionsList.innerHTML = '';
    res.precisions.forEach((p, idx) => {
        const pct = Math.max(0, Math.min(100, (p || 0) * 100));
        const row = document.createElement('div');
        row.className = 'precision-row';

        const label = document.createElement('span');
        label.textContent = `${idx + 1}-gram`;

        const track = document.createElement('div');
        track.className = 'precision-track';
        const fill = document.createElement('div');
        fill.className = 'precision-fill';
        fill.style.width = `${pct.toFixed(1)}%`;
        track.appendChild(fill);

        const val = document.createElement('span');
        val.className = 'precision-val';
        val.textContent = `${pct.toFixed(1)}%`;

        row.append(label, track, val);
        els.precisionsList.appendChild(row);
    });
}

function renderError(message) {
    els.errorBanner.textContent = message;
    els.errorBanner.hidden = false;
    els.bleuScore.textContent = '—';
    els.bleuPct.textContent = '';
    els.statBp.textContent = '—';
    els.statRatio.textContent = '—';
    els.statHypLen.textContent = '—';
    els.statRefLen.textContent = '—';
    els.precisionsList.innerHTML = '';
}

function recompute() {
    if (!wasmReady) return;
    try {
        const { predictions, references } = collectCorpus();
        const maxOrder = parseInt(els.maxOrder.value, 10);
        const smooth = els.smooth.checked;
        const t0 = performance.now();
        const res = compute_score(references, predictions, maxOrder, smooth, refLenMethod);
        const elapsedMs = performance.now() - t0;
        renderResult(res, elapsedMs);
    } catch (err) {
        renderError(err instanceof Error ? err.message : String(err));
    }
}

function setupControls() {
    els.preset.addEventListener('change', () => loadPreset(els.preset.value));
    els.maxOrder.addEventListener('change', recompute);
    els.smooth.addEventListener('change', recompute);
    els.addPairBtn.addEventListener('click', () => {
        addPair('', ['']);
        recompute();
    });

    els.refButtons.forEach((btn) => {
        btn.addEventListener('click', () => {
            refLenMethod = btn.dataset.refMethod === 'closest' ? 'closest' : 'shortest';
            els.refButtons.forEach((b) => {
                const active = b.dataset.refMethod === refLenMethod;
                b.classList.toggle('is-active', active);
                b.setAttribute('aria-pressed', String(active));
            });
            recompute();
        });
    });

    els.tabButtons.forEach((btn) => {
        btn.addEventListener('click', () => {
            const lang = btn.dataset.lang;
            els.tabButtons.forEach((b) => {
                const active = b.dataset.lang === lang;
                b.classList.toggle('is-active', active);
                b.setAttribute('aria-selected', String(active));
            });
            els.codeBlocks.forEach((block) => {
                block.hidden = block.dataset.code !== lang;
            });
        });
    });

    els.copyCodeBtn.addEventListener('click', async () => {
        const activeBlock = Array.from(els.codeBlocks).find((b) => !b.hidden);
        if (!activeBlock) return;
        try {
            await navigator.clipboard.writeText(activeBlock.textContent.trim());
            els.copyCodeBtn.textContent = 'Copied';
            setTimeout(() => {
                els.copyCodeBtn.textContent = 'Copy';
            }, 1400);
        } catch {
            els.copyCodeBtn.textContent = 'Copy';
        }
    });

    if (els.benchImg && els.lightbox) {
        els.benchImg.addEventListener('click', () => els.lightbox.classList.add('is-open'));
        els.lightbox.addEventListener('click', () => els.lightbox.classList.remove('is-open'));
        document.addEventListener('keydown', (e) => {
            if (e.key === 'Escape') els.lightbox.classList.remove('is-open');
        });
    }
}

async function main() {
    setupControls();
    loadPreset(els.preset.value);
    try {
        await init();
        wasmReady = true;
        els.status.textContent = 'WASM ready';
        els.status.classList.add('ready');
        recompute();
    } catch (err) {
        els.status.textContent = 'WASM failed';
        renderError(`Failed to initialize WebAssembly: ${err instanceof Error ? err.message : String(err)}`);
    }
}

main();
