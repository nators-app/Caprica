// Checks that the JavaScript player in demo/index.html agrees with the Rust
// validator: same content address, same dice, same localization sheet.
// Usage: node scripts/check-demo.mjs

import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import vm from 'node:vm';

const root = new URL('../', import.meta.url);
const html = readFileSync(new URL('demo/index.html', root), 'utf8');
const example = JSON.parse(readFileSync(new URL('examples/abyss_lighthouse_5lang.caprica.json', root), 'utf8'));
const sheet = readFileSync(new URL('examples/abyss_lighthouse_i18n.csv', root), 'utf8');

function between(open, close) {
  const start = html.indexOf(open);
  if (start < 0) throw new Error(`demo/index.html has no ${open}`);
  const from = start + open.length;
  return html.slice(from, html.indexOf(close, from));
}

const pkg = JSON.parse(between('<script type="application/json" id="caprica-package">', '</script>'));
const core = between('<script id="caprica-core">', '</script>');
const Caprica = vm.runInNewContext(`${core}\nCaprica`, { TextEncoder });

let failed = 0;
function check(name, ok) {
  console.log(`${ok ? 'ok  ' : 'FAIL'}  ${name}`);
  if (!ok) failed++;
}

const nodeSha = (text) => createHash('sha256').update(text, 'utf8').digest('hex');

check('sha256 matches Node for ASCII', Caprica.sha256Hex('abc') === nodeSha('abc'));
check('sha256 matches Node for CJK text', Caprica.sha256Hex(sheet) === nodeSha(sheet));
check('embedded package is the example package', Caprica.contentHash(pkg) === Caprica.contentHash(example));
check('content address verifies in JavaScript', Caprica.contentHash(pkg) === pkg.content_sha256);
check('dice vector shared with the Rust tests', Caprica.diceRoll('caprica', 'abyss-lighthouse', 'cave', 'c_search', 3, 0, 6) === 6);
check('exported sheet is byte-identical to examples/abyss_lighthouse_i18n.csv', Caprica.exportCsv(pkg) === sheet);

// Play the two witness paths printed by `caprica-validate` and one full good run.
function play(start, steps) {
  const game = Caprica.newGame(pkg, start, 'check');
  for (const step of steps) {
    if (!Caprica.take(pkg, game, step)) return `${step} refused at ${game.node}`;
  }
  return game.node;
}
check('apprentice can reach an ending', play('apprentice', ['c_enter', 'c_down', 'c_voice']) === 'end_lost');
check('survivor is gated by rule_light until the lamp has oil', play('survivor', ['c_climb', 'c_down']) === 'c_down refused at hall');
check('tier-3 choice is never required', play('apprentice', ['c_enter', 'c_tube']) === 'c_tube refused at hall');
check('rule_tide redirects to the high tide ending',
  play('survivor', ['c_salvage', 'c_refill', 'c_refill', 'c_refill']) === 'end_tide');
check('best ending is reachable without AI',
  play('apprentice', ['c_fill', 'c_logbook', 'c_up', 'c_table', 'c_back', 'c_down', 'c_search', 'c_take',
    'c_down', 'c_voice', 'c_listen', 'c_up', 'c_unlock', 'c_word']) === 'end_dawn');

if (failed) {
  console.error(`${failed} check(s) failed`);
  process.exit(1);
}
console.log('demo agrees with the validator');
