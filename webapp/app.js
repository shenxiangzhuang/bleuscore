import { compute_score } from 'bleuscore-js';

let predictionCounter = 0;

class BleuScoreApp {
    constructor() {
        this.refLenMethod = 'shortest';
        this.initializeElements();
        this.setupEventListeners();
        this.updateRefLenMode(this.refLenMethod);
        this.addInitialPrediction();
        window.app = this;
    }

    initializeElements() {
        this.predictionsContainer = document.getElementById('predictions-container');
        this.addPredictionBtn = document.getElementById('add-prediction-btn');
        this.ngramSelect = document.getElementById('ngram');
        this.smoothingCheckbox = document.getElementById('smoothing');
        this.refLenModeButtons = document.querySelectorAll('.mode-option[data-ref-len-method]');
        this.calculateBtn = document.getElementById('calculate-btn');
        this.loadingDiv = document.getElementById('loading');
        this.resultsDiv = document.getElementById('results');
        this.errorDiv = document.getElementById('error');
        this.defaultState = document.getElementById('default-state');
        this.scoreSpan = document.getElementById('score');
        this.scoreMeaning = document.getElementById('score-meaning');
        this.brevityPenaltySpan = document.getElementById('brevity-penalty');
        this.lengthRatioSpan = document.getElementById('length-ratio');
        this.ngramContainer = document.getElementById('ngram-precisions');
    }

    setupEventListeners() {
        this.calculateBtn.addEventListener('click', () => this.calculateScore());
        this.addPredictionBtn.addEventListener('click', () => this.addPrediction());
        this.refLenModeButtons.forEach((button) => {
            button.addEventListener('click', () => {
                this.updateRefLenMode(button.dataset.refLenMethod);
            });
        });

        document.addEventListener('keydown', (e) => {
            if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
                e.preventDefault();
                this.calculateScore();
            }
        });
    }

    updateRefLenMode(method) {
        this.refLenMethod = method === 'closest' ? 'closest' : 'shortest';
        document.body.dataset.refLenMethod = this.refLenMethod;

        this.refLenModeButtons.forEach((button) => {
            const isActive = button.dataset.refLenMethod === this.refLenMethod;
            button.classList.toggle('is-active', isActive);
            button.setAttribute('aria-pressed', String(isActive));
        });
    }

    addInitialPrediction() {
        this.addPrediction('hello there general kenobi', [
            'hello there general kenobi',
            'hello there !',
        ]);
        this.addPrediction('foo bar foobar', ['foo bar foobar']);
    }

    addPrediction(predictionText = '', referenceTexts = []) {
        predictionCounter++;
        const predictionId = `prediction-${predictionCounter}`;
        const refs = referenceTexts.length === 0 ? [''] : referenceTexts;

        const predictionItem = document.createElement('div');
        predictionItem.className = 'prediction-card';
        predictionItem.dataset.predictionId = predictionId;

        predictionItem.innerHTML = `
            <div class="prediction-header">
                <div class="prediction-label">
                    <div class="prediction-number">${predictionCounter}</div>
                    Prediction
                </div>
                <button class="btn btn-destructive btn-sm" onclick="this.closest('.prediction-card').remove()">
                    <svg width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                        <line x1="18" y1="6" x2="6" y2="18"></line>
                        <line x1="6" y1="6" x2="18" y2="18"></line>
                    </svg>
                </button>
            </div>
            <div class="space-y-3">
                <div>
                    <label class="label">Translation Text</label>
                    <textarea class="textarea" rows="1" placeholder="Enter your machine translation prediction..." data-prediction-input></textarea>
                </div>
                <div>
                    <div class="flex items-center justify-between mb-2">
                        <div class="reference-header">Reference Translations</div>
                        <button class="btn btn-ghost btn-sm" onclick="app.addReference('${predictionId}')">
                            <svg width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                                <line x1="12" y1="5" x2="12" y2="19"></line>
                                <line x1="5" y1="12" x2="19" y2="12"></line>
                            </svg>
                            Add Ref
                        </button>
                    </div>
                    <div class="references-container space-y-1" data-prediction-id="${predictionId}"></div>
                </div>
            </div>
        `;

        predictionItem.querySelector('[data-prediction-input]').value = predictionText;
        this.predictionsContainer.appendChild(predictionItem);
        refs.forEach((text) => this.addReference(predictionId, text));
    }

    addReference(predictionId, referenceText = '') {
        const referencesContainer = document.querySelector(
            `.references-container[data-prediction-id="${predictionId}"]`,
        );
        if (!referencesContainer) return;

        const referenceItem = document.createElement('div');
        referenceItem.className = 'reference-item';
        referenceItem.innerHTML = `
            <div class="flex items-center gap-2 w-full">
                <span class="badge badge-secondary">Ref</span>
                <textarea class="textarea flex-1" rows="1" placeholder="Enter reference translation..."></textarea>
                <button class="btn btn-destructive btn-sm" onclick="this.closest('.reference-item').remove()">
                    <svg width="8" height="8" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                        <line x1="18" y1="6" x2="6" y2="18"></line>
                        <line x1="6" y1="6" x2="18" y2="18"></line>
                    </svg>
                </button>
            </div>
        `;

        referenceItem.querySelector('textarea').value = referenceText;
        referencesContainer.appendChild(referenceItem);
    }

    showLoading() {
        this.defaultState.style.display = 'none';
        this.loadingDiv.style.display = 'block';
        this.resultsDiv.style.display = 'none';
        this.errorDiv.style.display = 'none';
        this.calculateBtn.disabled = true;
        this.calculateBtn.textContent = 'Calculating...';
    }

    hideLoading() {
        this.loadingDiv.style.display = 'none';
        this.calculateBtn.disabled = false;
        this.calculateBtn.textContent = '🚀 Calculate BLEU Score';
    }

    showError(message) {
        const errorMessage = document.getElementById('error-message');
        if (errorMessage) {
            errorMessage.textContent = message;
        }
        this.errorDiv.style.display = 'block';
        this.resultsDiv.style.display = 'none';
        this.defaultState.style.display = 'none';
    }

    showResults(score, brevityPenalty, lengthRatio, precisions, translationLength, referenceLength) {
        this.errorDiv.style.display = 'none';
        this.defaultState.style.display = 'none';
        this.resultsDiv.style.display = 'block';
        this.scoreSpan.textContent = score.toFixed(4);

        let scoreClass = 'score-poor';
        let meaning = 'Poor';
        if (score >= 0.8) {
            scoreClass = 'score-excellent';
            meaning = 'Excellent';
        } else if (score >= 0.6) {
            scoreClass = 'score-good';
            meaning = 'Good';
        } else if (score >= 0.4) {
            scoreClass = 'score-fair';
            meaning = 'Fair';
        }

        this.scoreSpan.className = scoreClass;
        this.scoreMeaning.textContent = meaning;
        this.scoreMeaning.className = scoreClass;

        document.getElementById('bleu-detailed').textContent = score.toFixed(6);
        this.brevityPenaltySpan.textContent = brevityPenalty.toFixed(6);
        this.lengthRatioSpan.textContent = lengthRatio.toFixed(6);
        document.getElementById('translation-length').textContent = translationLength.toString();
        document.getElementById('reference-length').textContent = referenceLength.toString();

        this.ngramContainer.innerHTML = '';
        precisions.forEach((precision, i) => {
            const precisionDiv = document.createElement('div');
            precisionDiv.className = 'precision-item';
            const percentage = ((precision || 0) * 100).toFixed(1);
            precisionDiv.innerHTML = `
                <div class="precision-label text-sm">${i + 1}-gram</div>
                <div class="precision-bar flex-1">
                    <div class="precision-fill" style="width: ${percentage}%"></div>
                </div>
                <div class="precision-value text-sm">${percentage}%</div>
            `;
            this.ngramContainer.appendChild(precisionDiv);
        });
    }

    extractData() {
        const predictionItems = document.querySelectorAll('.prediction-card');
        const predictions = [];
        const references = [];

        for (const item of predictionItems) {
            const predictionText = item.querySelector('[data-prediction-input]').value.trim();
            if (!predictionText) continue;

            const predictionReferences = [];
            for (const refTextarea of item.querySelectorAll('.reference-item textarea')) {
                const refText = refTextarea.value.trim();
                if (refText) predictionReferences.push(refText);
            }

            if (predictionReferences.length === 0) {
                throw new Error(`Prediction "${predictionText}" has no valid references`);
            }

            predictions.push(predictionText);
            references.push(predictionReferences);
        }

        if (predictions.length === 0) {
            throw new Error('No valid predictions found. Please add at least one prediction with references.');
        }

        return { predictions, references };
    }

    calculateScore() {
        try {
            this.showLoading();
            const { predictions, references } = this.extractData();
            const maxOrder = parseInt(this.ngramSelect.value, 10);
            const smooth = this.smoothingCheckbox.checked;
            const result = compute_score(references, predictions, maxOrder, smooth, this.refLenMethod);
            this.showResults(
                result.bleu,
                result.brevity_penalty,
                result.length_ratio,
                result.precisions,
                result.translation_length,
                result.reference_length,
            );
        } catch (error) {
            this.showError(`Error: ${error.message}`);
        } finally {
            this.hideLoading();
        }
    }
}

function startApp() {
    new BleuScoreApp();
}

if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', startApp);
} else {
    startApp();
}
