// Tests for skills/angular-migration/scripts/angular_migration_guidelines.mjs, run as a separate process (as the
// agent runs it), offline: --source on frozen excerpts, or --base-url to a local HTTP server that imitates
// raw.githubusercontent.com.
import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const SCRIPT = fileURLToPath(new URL('../../skills/angular-migration/scripts/angular_migration_guidelines.mjs', import.meta.url));
const FIXTURES = fileURLToPath(new URL('./fixtures/angular-migration/', import.meta.url));
const fixture = (name: string): string => path.join(FIXTURES, name);
const RECOMMENDATIONS = fixture('recommendations.ts.txt');

interface Step { step: string; action: string; possibleIn: number; necessaryAsOf: number; level: number }
interface Guide { from: number; to: number; level: number; totalSteps: number; latestKnownMajor: number; siteUrl: string; before: Step[]; during: Step[]; after: Step[] }
interface Result { status: number | null; stdout: string; stderr: string }

/** Runs the script without blocking the event loop (the local HTTP server must be able to answer). */
function run(...args: string[]): Promise<Result> {
  return runWithEnv({}, ...args);
}

/** Environment without proxy variables, plus `extra`. */
function runWithEnv(extra: Record<string, string>, ...args: string[]): Promise<Result> {
  const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^(https?_proxy|no_proxy|node_use_env_proxy)$/i.test(k)));
  return new Promise((resolve) => {
    execFile(process.execPath, [SCRIPT, ...args], { encoding: 'utf8', env: { ...env, ...extra } }, (error, stdout, stderr) => {
      const status = error ? (typeof error.code === 'number' ? error.code : null) : 0;
      resolve({ status, stdout, stderr });
    });
  });
}

async function json<T>(...args: string[]): Promise<T> {
  const result = await run(...args, '--format', 'json');
  assert.equal(result.status, 0, result.stderr);
  return JSON.parse(result.stdout) as T;
}

const guide = (...args: string[]): Promise<Guide> => json<Guide>('guide', '--source', RECOMMENDATIONS, ...args);
const names = (steps: Step[]): string[] => steps.map((s) => s.step);

/** Runs the guide command on a copy of the excerpt changed by `edit`. */
async function guideOnVariant(edit: (text: string) => string): Promise<Result> {
  const dir = await mkdtemp(path.join(os.tmpdir(), 'angular-migration-guidelines-'));
  try {
    const file = path.join(dir, 'recommendations.ts');
    await writeFile(file, edit(await readFile(RECOMMENDATIONS, 'utf8')));
    return await run('guide', '--source', file, '--from', '15', '--to', '17');
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
}

test('guide: before / during / after sorting of update.component.ts, without options', async () => {
  const g = await guide('--from', '15', '--to', '17');
  assert.equal(g.totalSteps, 8);
  assert.equal(g.level, 3);
  assert.equal(g.latestKnownMajor, 18);
  assert.equal(g.siteUrl, 'https://angular.dev/update-guide?v=15.0-17.0&l=3');
  assert.deepEqual(names(g.before), ['before']);
  // windows: false is shown as long as the Windows option is unchecked; Material and ngUpgrade are hidden.
  assert.deepEqual(names(g.during), ['during-v16', 'not-windows-v17']);
  assert.deepEqual(names(g.after), ['after']);
});

test('guide: Material, ngUpgrade and Windows options', async () => {
  const g = await guide('--from', '15', '--to', '17', '--material', '--ngupgrade', '--windows');
  assert.deepEqual(names(g.during), ['during-v16', 'material-v17', 'ngupgrade-v17']);
});

test('guide: "15.0" and "v15" accepted as "15"', async () => {
  assert.deepEqual(await guide('--from', '15.0', '--to', 'v17'), await guide('--from', '15', '--to', '17'));
});

test('guide: concatenation, escapes and the package manager variable', async () => {
  const step = (await guide('--from', '15', '--to', '17')).during.find((s) => s.step === 'during-v16');
  assert.equal(step?.action, "Run `ng update @angular/core@16 @angular/cli@16`, then `npm install rxjs@7` (the app's build passes).");
});

test('guide: Markdown grouped by required version, actions on one line', async () => {
  const result = await run('guide', '--source', RECOMMENDATIONS, '--from', '15', '--to', '17');
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /^# Angular update guide 15\.0 → 17\.0 \(advanced level\)$/m);
  assert.match(result.stdout, /^### Required in v16$/m);
  assert.match(result.stdout, /^### Required in v17$/m);
  assert.match(result.stdout, /Step hidden on Windows, on two lines\./);
  assert.match(result.stdout, /https:\/\/angular\.dev\/update-guide\?v=15\.0-17\.0&l=3/);
});

test('guide: target version missing from the data → exit code 1', async () => {
  const result = await run('guide', '--source', RECOMMENDATIONS, '--from', '15', '--to', '19');
  assert.equal(result.status, 1);
  assert.match(result.stderr, /target version 19 missing from the data \(latest known version: 18\)/);
});

test('guide: unexpected format → exit code 1, never a partial guide', async () => {
  const cases: Array<[string, (t: string) => string, RegExp]> = [
    ['unknown field in a step', (t) => t.replace("step: 'before',", "step: 'before',\n    ssr: true,"), /unknown field "ssr"/],
    ['unknown field in the interface', (t) => t.replace('windows?: boolean;', 'windows?: boolean;\n  ssr?: boolean;'), /unknown field "ssr" in the Step interface/],
    ['${…} expression in a string', (t) => t.replace('`Step hidden on Windows,', '`Step ${version} hidden,'), /\$\{…\} expression is not supported/],
    ['computed value', (t) => t.replace('possibleIn: 1400,\n    necessaryAsOf: 1600,', 'possibleIn: 1400,\n    necessaryAsOf: getVersion(),'), /unsupported value "getVersion"/],
    ['no step', (t) => t.replace(/RECOMMENDATIONS: Step\[\] = \[[\s\S]*\];/, 'RECOMMENDATIONS: Step[] = [];'), /no step read/],
    ['renamed array', (t) => t.replace('RECOMMENDATIONS', 'STEPS'), /array RECOMMENDATIONS not found/],
    ['required field missing', (t) => t.replace("step: 'after',", ''), /field step missing/],
  ];
  for (const [name, edit, message] of cases) {
    const result = await guideOnVariant(edit);
    assert.equal(result.status, 1, name + ': ' + result.stderr);
    assert.equal(result.stdout, '', name + ': no output expected');
    assert.match(result.stderr, message, name);
  }
});

test('migrations: list read from the page cards, link to the version site', async () => {
  const list = await json<{ site: string; migrations: Array<{ name: string; title: string; summary: string }> }>('migrations', '--to', '22', '--source', fixture('overview.md.txt'));
  assert.equal(list.site, 'https://v22.angular.dev/reference/migrations');
  assert.deepEqual(list.migrations.map((m) => m.name), ['standalone', 'control-flow', 'signal-inputs']);
  assert.equal(list.migrations[1]?.summary, 'Built-in Control Flow Syntax replaces `*ngFor`, `*ngIf` and `*ngSwitch`.');
  assert.equal((list as unknown as { guides: unknown }).guides, null, 'guides not checked with --source');
});

test('migrations and migration: no references before 18, without error', async () => {
  for (const args of [['migrations', '--to', '17'], ['migration', 'control-flow', '--to', '15']]) {
    const result = await run(...args);
    assert.equal(result.status, 0, result.stderr);
    assert.match(result.stdout, /No migration references for a target before 18/);
  }
});

test('migration: documentation tags converted, ng generate command found', async () => {
  const page = await json<{ commands: string[]; content: string; site: string }>('migration', 'control-flow', '--to', '20', '--source', fixture('control-flow.md.txt'));
  assert.deepEqual(page.commands, ['ng generate @angular/core:control-flow']);
  assert.equal(page.site, 'https://v20.angular.dev/reference/migrations/control-flow');
  assert.match(page.content, /```shell\n+ng generate @angular\/core:control-flow\n+```/);
  assert.match(page.content, /\[video : https:\/\/example\.com\/video\]/);
  assert.match(page.content, /Review the templates after the migration\./);
  assert.doesNotMatch(page.content, /<docs-/);
});

test('versions: rows of each version crossed, "\\|" kept in cells', async () => {
  const v = await json<{ versions: Array<{ major: number; rows: Array<{ angular: string; node: string }> }> }>('versions', '--from', '19', '--to', '22', '--source', fixture('versions.md.txt'));
  assert.deepEqual(v.versions.map((x) => [x.major, x.rows.length]), [[19, 1], [20, 2], [21, 0], [22, 1]]);
  assert.equal(v.versions[3]?.rows[0]?.node, '^22.22.3 || ^24.15.0 || ^26.0.0');
  const md = await run('versions', '--from', '19', '--to', '22', '--source', fixture('versions.md.txt'));
  assert.match(md.stdout, /^\| 20\.2\.x \\\|\\\| 20\.3\.x \| \^20\.19\.0/m);
  assert.match(md.stdout, /Missing from the table: 21/);
});

test('migrations: latest stable N.x.x branch, prerelease skipped (local server)', async () => {
  const files: Record<string, string> = {
    '/22.0.x/package.json': '{"version": "22.0.5"}',
    '/22.1.x/package.json': '{"version": "22.1.3"}',
    '/22.2.x/package.json': '{"version": "22.2.0-rc.0"}',
    '/22.1.x/adev/src/content/reference/migrations/overview.md': await readFile(fixture('overview.md.txt'), 'utf8'),
    '/22.1.x/adev/src/content/reference/migrations/control-flow.md': await readFile(fixture('control-flow.md.txt'), 'utf8'),
    // Command name different from the page name; standalone.md missing: page listed but missing from the branch.
    '/22.1.x/adev/src/content/reference/migrations/signal-inputs.md': '# Signal inputs\n\nRun `ng generate @angular/core:signal-input-migration`.\n',
    // Modernization guides: two present out of six; status read from the guide, or from statusPath (Signal Forms).
    '/22.1.x/adev/src/content/guide/zoneless.md': '# Zoneless\n\nThe API is currently experimental.\n\nRun `ng update @angular/core --name zoneless-check` then `ng g @schematics/angular:demo`.\n',
    '/22.1.x/adev/src/content/guide/forms/signals/migration.md': '# Migrating to Signal Forms\n\nUse compatForm.\n',
    '/22.1.x/adev/src/content/guide/forms/signals/overview.md': '# Signal Forms\n\nCRITICAL: Signal Forms are [experimental](/reference/releases#experimental).\n',
  };
  const requested: string[] = [];
  const server = createServer((req, res) => {
    requested.push(req.url ?? '');
    const body = files[req.url ?? ''];
    res.writeHead(body === undefined ? 404 : 200).end(body ?? 'Not Found');
  });
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
  try {
    const base = 'http://127.0.0.1:' + (server.address() as AddressInfo).port;
    const list = await json<{ ref: string; version: string; migrations: Array<{ name: string; commands: string[] | null }> }>('migrations', '--to', '22', '--base-url', base);
    assert.equal(list.ref, '22.1.x');
    assert.equal(list.version, '22.1.3');
    assert.deepEqual(list.migrations.map((m) => [m.name, m.commands]), [
      ['standalone', null],
      ['control-flow', ['ng generate @angular/core:control-flow']],
      ['signal-inputs', ['ng generate @angular/core:signal-input-migration']],
    ]);
    const guides = (list as unknown as { guides: Array<{ name: string; site: string; status: string | null }> }).guides;
    assert.deepEqual(guides, [
      { name: 'zoneless', title: 'Zoneless application (without ZoneJS)', site: 'https://v22.angular.dev/guide/zoneless', status: 'The API is currently experimental.', commands: ['ng update @angular/core --name zoneless-check', 'ng g @schematics/angular:demo'] },
      { name: 'signal-forms', title: 'Signal Forms', site: 'https://v22.angular.dev/guide/forms/signals/migration', status: 'CRITICAL: Signal Forms are [experimental](/reference/releases#experimental).', commands: [] },
    ]);
    const md = await run('migrations', '--to', '22', '--base-url', base);
    assert.match(md.stdout, /^## Modernizations described in other guides$/m);
    assert.match(md.stdout, /\(zoneless\): https:\/\/v22\.angular\.dev\/guide\/zoneless; status at the top of the page: "The API is currently experimental\."/);
    assert.doesNotMatch(md.stdout, /\(onpush\)/, 'a guide missing from the branch is not proposed');
    assert.match(md.stdout, /\(signal-inputs\): .*; command: `ng generate @angular\/core:signal-input-migration`$/m);
    assert.match(md.stdout, /\(standalone\): .*; page missing from the branch$/m);
    assert.match(md.stdout, /\(signal-forms\): .*; no command in the page/);
    // A command name (schematic or ng update --name) is accepted instead of the page name.
    const byCommand = await json<{ name: string; requested: string; kind: string }>('migration', 'signal-input-migration', '--to', '22', '--base-url', base);
    assert.deepEqual([byCommand.name, byCommand.requested, byCommand.kind], ['signal-inputs', 'signal-input-migration', 'reference']);
    const byGuideCommand = await run('migration', 'zoneless-check', '--to', '22', '--base-url', base);
    assert.match(byGuideCommand.stdout, /^- "zoneless-check" is the name of a command of the page "zoneless"/);
    const zoneless = await json<{ kind: string; site: string; status: string; commands: string[] }>('migration', 'zoneless', '--to', '22', '--base-url', base);
    assert.equal(zoneless.kind, 'guide');
    assert.equal(zoneless.site, 'https://v22.angular.dev/guide/zoneless');
    assert.equal(zoneless.status, 'The API is currently experimental.');
    assert.deepEqual(zoneless.commands, ['ng update @angular/core --name zoneless-check', 'ng g @schematics/angular:demo']);
    const signalForms = await json<{ status: string }>('migration', 'signal-forms', '--to', '22', '--base-url', base);
    assert.match(signalForms.status, /^CRITICAL: Signal Forms are \[experimental\]/);
    const absentGuide = await run('migration', 'onpush', '--to', '22', '--base-url', base);
    assert.equal(absentGuide.status, 1);
    assert.match(absentGuide.stderr, /migration "onpush" missing in Angular 22/);
    assert.ok(requested.includes('/22.3.x/package.json'), 'branches are tried up to the first missing one');
    const page = await json<{ ref: string; commands: string[] }>('migration', 'control-flow', '--to', '22', '--base-url', base);
    assert.equal(page.ref, '22.1.x');
    const missing = await run('migration', 'unknown', '--to', '22', '--base-url', base);
    assert.equal(missing.status, 1);
    assert.match(missing.stderr, /migration "unknown" missing in Angular 22 \(22\.1\.x\): neither a known page name nor a known command name/);
    const unreleased = await run('migrations', '--to', '23', '--base-url', base);
    assert.equal(unreleased.status, 1);
    assert.match(unreleased.stderr, /no stable 23\.x\.x branch/);
  } finally {
    server.close();
  }
});

test('invalid arguments or missing file → exit code 2', async () => {
  const cases: Array<[string[], RegExp]> = [
    [[], /expected a command/],
    [['unknown', '--to', '17'], /expected a command/],
    [['guide', '--from', '17', '--to', '15'], /must be greater/],
    [['guide', '--to', '17'], /--from is required/],
    [['migrations'], /--to is required/],
    [['migration', '--to', '22'], /expected a name/],
    [['migration', '../x', '--to', '22'], /expected a name/],
    [['guide', '--from', '15.1', '--to', '17'], /expected a major version/],
    [['guide', '--from', '15', '--to', '17', '--ref', 'main/../x'], /invalid --ref/],
    [['guide', '--from', '15', '--to', '17', '--base-url', 'file:///etc'], /--base-url/],
    [['guide', '--from', '15', '--to', '17', '--base-url', 'https://mirror.example.com/angular'], /host not allowed/],
    [['guide', '--from', '15', '--to', '17', '--base-url', 'http://raw.githubusercontent.com/angular/angular'], /host not allowed/],
    [['guide', '--from', '15', '--to', '17', '--base-url', 'https://raw.githubusercontent.com/other/repo'], /host not allowed/],
    [['guide', '--from', '15', '--to', '17', '--base-url', 'https://raw.githubusercontent.com/angular/angular-fork'], /host not allowed/],
    [['guide', '--from', '15', '--to', '17', '--base-url', 'https://raw.githubusercontent.com/angular/angular/../../other/repo'], /host not allowed/],
    [['guide', '--from', '15', '--to', '17', '--base-url', 'https://user:secret@raw.githubusercontent.com/angular/angular'], /host not allowed/],
    [['guide', '--from', '15', '--to', '17', '--format', 'html'], /--format/],
    [['guide', '--from', '15', '--to', '17', '--unknown'], /unknown argument/],
  ];
  for (const [args, message] of cases) {
    const result = await run(...args, '--source', RECOMMENDATIONS);
    assert.equal(result.status, 2, args.join(' '));
    assert.match(result.stderr, message, args.join(' '));
  }
  const missing = await run('guide', '--source', path.join(os.tmpdir(), 'missing-file-angular-migration.ts'), '--from', '15', '--to', '17');
  assert.equal(missing.status, 2);
  assert.match(missing.stderr, /cannot read .*/);
  for (const file of ['/home/user/.env', '/home/user/.ssh/id_rsa', 'config.json']) {
    const refused = await run('guide', '--source', file, '--from', '15', '--to', '17');
    assert.equal(refused.status, 2, file);
    assert.match(refused.stderr, /--source: expected a documentation file/, file);
  }
});

test('redirects: followed under --base-url, refused elsewhere (other path or other host)', async () => {
  const versions = await readFile(fixture('versions.md.txt'), 'utf8');
  const server = createServer((req, res) => {
    if (req.url?.startsWith('/inside/moved/')) res.writeHead(200).end(versions);
    else if (req.url?.startsWith('/inside/')) res.writeHead(302, { location: req.url.replace('/inside/', '/inside/moved/') }).end();
    else if (req.url?.startsWith('/out/')) res.writeHead(302, { location: req.url.replace('/out/', '/target/') }).end();
    else if (req.url?.startsWith('/up/')) res.writeHead(302, { location: '../../../target/x' }).end();
    else if (req.url?.startsWith('/external/')) res.writeHead(302, { location: 'https://mirror.example.com' + req.url }).end();
    else if (req.url?.startsWith('/target/')) res.writeHead(200).end(versions);
    else res.writeHead(404).end();
  });
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
  try {
    const base = 'http://127.0.0.1:' + (server.address() as AddressInfo).port;
    const followed = await run('versions', '--from', '21', '--to', '22', '--base-url', base + '/inside');
    assert.equal(followed.status, 0, followed.stderr);
    for (const prefix of ['/external', '/out', '/up']) {
      const refused = await run('versions', '--from', '21', '--to', '22', '--base-url', base + prefix);
      assert.equal(refused.status, 2, prefix);
      assert.match(refused.stderr, /redirect refused outside --base-url/, prefix);
    }
  } finally {
    server.close();
  }
});

test('proxy: HTTPS_PROXY used by fetch (rerun with --use-env-proxy)', { skip: !process.allowedNodeEnvironmentFlags.has('--use-env-proxy') }, async () => {
  // A proxy on a closed port: connection refused by the proxy, not a host name not found (direct access).
  const result = await runWithEnv({ HTTPS_PROXY: 'http://127.0.0.1:9' }, 'versions', '--from', '21', '--to', '22', '--base-url', 'https://raw.githubusercontent.com/angular/angular');
  assert.equal(result.status, 2, result.stderr);
  assert.match(result.stderr, /\(ECONNREFUSED\)/);
});
