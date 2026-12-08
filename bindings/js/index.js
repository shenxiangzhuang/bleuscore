import init, { compute_score } from './pkg/bleuscore_js.js';

async function main() {
    await init();
    const bleuResult = compute_score(
        [
            ['hello there general kenobi', 'hello there !'],
            ['foo bar foobar'],
        ],
        ['hello there general kenobi', 'foo bar foobar'],
        4,
        false,
        'shortest',
    );
    console.log(bleuResult);
}

main().catch((error) => {
    console.error('Failed to run bleuscore-js:', error);
});
