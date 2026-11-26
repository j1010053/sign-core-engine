const { test, before } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { performance } = require('node:perf_hooks');
const { Registry, parseRawGrammar, INITIAL } = require('vscode-textmate');
const { loadWASM, OnigScanner, OnigString } = require('vscode-oniguruma');

const root = path.resolve(__dirname, '..');
const grammars = {};
before(async () => {
  const wasm = fs.readFileSync(require.resolve('vscode-oniguruma/release/onig.wasm'));
  await loadWASM(wasm.buffer.slice(wasm.byteOffset, wasm.byteOffset + wasm.byteLength));
  const registry = new Registry({
    onigLib: Promise.resolve({
      createOnigScanner: patterns => new OnigScanner(patterns),
      createOnigString: value => new OnigString(value),
    }),
    loadGrammar: async scope => {
      const name = { 'source.langcraft': 'langcraft', 'source.langcraft.changeset': 'changeset' }[scope];
      if (!name) return null;
      const file = path.join(root, 'syntaxes', `${name}.tmLanguage.json`);
      return parseRawGrammar(fs.readFileSync(file, 'utf8'), file);
    },
  });
  grammars.lang = await registry.loadGrammar('source.langcraft');
  grammars.chg = await registry.loadGrammar('source.langcraft.changeset');
});

function tokenize(source, kind = 'lang') {
  let state = INITIAL;
  return source.split(/\r?\n/).map(line => {
    const result = grammars[kind].tokenizeLine(line, state, 200);
    assert.equal(result.stoppedEarly, false, `tokenizer timed out: ${line.slice(0, 80)}`);
    state = result.ruleStack;
    return { line, tokens: result.tokens };
  });
}

function scopesAt(row, text) {
  const offset = row.line.indexOf(text);
  assert.notEqual(offset, -1, `missing text ${text}`);
  return row.tokens.find(token => token.startIndex <= offset && token.endIndex > offset).scopes;
}

function has(row, text, scope) {
  const scopes = scopesAt(row, text);
  assert.ok(scopes.some(value => value.startsWith(scope)), `${text}: expected ${scope}, got ${scopes}`);
}

function lacks(row, text, scope) {
  const scopes = scopesAt(row, text);
  assert.ok(!scopes.some(value => value.startsWith(scope)), `${text}: unexpected ${scope}, got ${scopes}`);
}

test('declarations, generic traits, feature values and Unicode names', () => {
  const rows = tokenize('export global trait Agreement<T: Noun>:\n    syn:\n        feature:\n            number = enum(sg, pl)\nsign 貓咪:\n    belongs Noun');
  has(rows[0], 'export', 'storage.modifier');
  has(rows[0], 'global', 'storage.modifier');
  has(rows[0], 'trait', 'storage.type');
  has(rows[0], 'Agreement', 'entity.name.type');
  has(rows[1], 'syn', 'entity.name.section');
  has(rows[3], 'number', 'variable.other.property');
  has(rows[3], 'enum', 'support.function');
  has(rows[4], '貓咪', 'entity.name.type');
  has(rows[5], 'Noun', 'entity.other.inherited-class');
});

test('multiline block comments recover before the following declaration', () => {
  const rows = tokenize('/* 註解\nsign hidden:\n*/ sign Visible:\n    phon:\n        /kat/');
  has(rows[1], 'sign', 'comment.block');
  lacks(rows[2], 'Visible', 'comment');
  has(rows[4], 'kat', 'string.other.phon');
});

test('IPA combining marks and references inside phon templates', () => {
  const rows = tokenize('        /t͡ʃaːŋ˥ {$slot.主語} {$self.phon}/\n        number => $slot.head.syn.number');
  has(rows[0], 't͡ʃaːŋ˥', 'string.other.phon');
  has(rows[0], '$slot.主語', 'variable.language');
  has(rows[0], '$self.phon', 'variable.language');
  has(rows[1], '=>', 'keyword.operator');
  has(rows[1], '$slot.head.syn.number', 'variable.language');
});

test('sound-change environment slash and word boundary are not strings or comments', () => {
  const rows = tokenize('        a => e / _ # @stage word\n        number => sg / [Noun]\nsign after:');
  for (const row of rows.slice(0, 2)) {
    has(row, '/', 'keyword.operator');
    lacks(row, '/', 'string');
    lacks(row, '/', 'comment');
  }
  has(rows[0], '#', 'keyword.operator');
  has(rows[0], '@stage', 'storage.modifier.stage');
  has(rows[2], 'sign', 'storage.type');
});

test('changeset labels, selectors, strings, identities and embedded lang blocks', () => {
  const rows = tokenize('#12:\n    update sign("cat").name = kitten\n    insert into node(language, @evo:test:7) at end:\n        sign dog:\n            phon:\n                /dɔɡ/\n    base_source = sha256:012abc', 'chg');
  has(rows[0], '12', 'constant.numeric.statement');
  lacks(rows[0], '#', 'comment');
  has(rows[1], 'update', 'keyword.control.changeset');
  has(rows[1], 'sign', 'support.function.selector');
  has(rows[1], 'cat', 'string.quoted.double');
  has(rows[2], '@evo:test:7', 'variable.other.reference');
  has(rows[3], 'dog', 'entity.name.type');
  has(rows[5], 'dɔɡ', 'string.other.phon');
  has(rows[6], 'sha256:012abc', 'constant.other.digest');
});

test('changeset comments and phon strings protect embedded operation words', () => {
  const rows = tokenize('/* #3:\n    delete sign("cat")\n*/\n#4:\n    insert into language at end:\n        sign move:\n            phon:\n                /delete/\n    update sign("move").def[phon].value = /kat/', 'chg');
  has(rows[1], 'delete', 'comment.block');
  has(rows[3], '4', 'constant.numeric.statement');
  has(rows[5], 'move', 'entity.name.type');
  has(rows[7], 'delete', 'string.other.phon');
  lacks(rows[7], 'delete', 'keyword.control');
  has(rows[8], 'kat', 'string.other.phon');
});

test('unfinished string or phon edits do not color the next line as a string', () => {
  for (const first of ['    /unfinished', '    /{$slot.head', '    label = "unfinished']) {
    const rows = tokenize(`${first}\nsign next:`);
    lacks(rows[1], 'sign', 'string');
    has(rows[1], 'next', 'entity.name.type');
  }
});

test('function package declarations and guards share changeset highlighting', () => {
  const rows = tokenize('package std:grammaticalization:\nfunction Future(target [Verb]):\n    choose:\n        VerbToTense(target, tense: FUTURE) / path(target, core, FUTURE)', 'chg');
  has(rows[0], 'package', 'storage.type.changeset');
  has(rows[0], 'std:grammaticalization', 'entity.name.function.changeset');
  has(rows[1], 'Future', 'entity.name.function.changeset');
  has(rows[2], 'choose', 'keyword.control.changeset');
  has(rows[3], 'VerbToTense', 'entity.name.function');
  has(rows[3], '/', 'keyword.operator');
  lacks(rows[3], '/', 'string');
});

test('quoted escapes, case branches and numeric weights', () => {
  const rows = tokenize('    name = "a\\"b"\n    case [syn.number]:\n        [plural]: noun()\n    weight = -1.25e-2');
  has(rows[0], '\\"', 'constant.character.escape');
  has(rows[1], 'case', 'keyword.control');
  has(rows[2], 'noun', 'entity.name.function');
  has(rows[3], '-1.25e-2', 'constant.numeric');
});

test('manifest and editor configuration use the two intended language modes', () => {
  const manifest = JSON.parse(fs.readFileSync(path.join(root, 'package.json'), 'utf8'));
  assert.deepEqual(manifest.contributes.languages.flatMap(language => language.extensions), ['.lang', '.chg']);
  for (const contribution of [...manifest.contributes.languages, ...manifest.contributes.grammars]) {
    assert.ok(fs.existsSync(path.join(root, contribution.path || contribution.configuration)));
  }
  const config = JSON.parse(fs.readFileSync(path.join(root, 'language-configuration.json'), 'utf8'));
  assert.deepEqual(config.comments, { blockComment: ['/*', '*/'] });
  assert.ok(new RegExp(config.indentationRules.increaseIndentPattern).test('    sign cat:'));
  assert.equal(manifest.main, undefined, 'syntax-only extension does not need executable code');
});

test('bundled examples and repository tutorial corpus tokenize without timing out', t => {
  function collect(directory) {
    if (!fs.existsSync(directory)) return [];
    return fs.readdirSync(directory, { withFileTypes: true }).flatMap(entry => {
      const file = path.join(directory, entry.name);
      return entry.isDirectory() ? collect(file) : /\.(lang|chg)$/.test(file) ? [file] : [];
    });
  }
  const files = [
    ...collect(path.join(root, 'examples')),
    ...collect(path.resolve(root, '../../tutorials')),
    ...collect(path.resolve(root, '../../crates/language/lib')),
  ];
  const start = performance.now();
  let lines = 0;
  for (const file of files) lines += tokenize(fs.readFileSync(file, 'utf8'), file.endsWith('.chg') ? 'chg' : 'lang').length;
  t.diagnostic(`${files.length} files, ${lines} lines, ${Math.round(performance.now() - start)} ms (tokenization smoke check, not semantic validation)`);
});


test('nested declarations and recursive type arguments remain structural', () => {
  const rows = tokenize('export trait XP<T>:\n    export marker trait Bar<U: Box<T>>:\n    export sign leaf:\n        belongs XP<Pair<N, V>>.Bar<N>\n        syn:\n            slots:\n                head [XP<Pair<N, V>>.Bar<N>]');
  has(rows[0], 'XP', 'entity.name.type');
  has(rows[0], 'T', 'entity.name.type');
  has(rows[1], 'Bar', 'entity.name.type');
  has(rows[1], 'Box', 'entity.name.type');
  has(rows[1], 'T', 'entity.name.type');
  has(rows[2], 'leaf', 'entity.name.type');
  has(rows[3], 'Pair', 'entity.name.type');
  has(rows[6], 'N', 'entity.name.type');
});
