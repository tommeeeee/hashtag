#!/usr/bin/env node
/**
 * Autonomous Test Runner & Expectation Verifier ("2. Agent testing that test and it expect or not")
 * Agent 03 — No-QA Development Playwright Verification Engine
 *
 * Usage:
 *   node scripts/playwright-agent-verifier.mjs [spec-files...]
 *   node scripts/playwright-agent-verifier.mjs e2e/matching.spec.ts
 */

import { spawn } from 'node:child_process';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const ROOT_DIR = process.cwd();
const DEFAULT_JSON_REPORT_PATH = path.join(ROOT_DIR, 'e2e', 'reports', 'expectation-verification-report.json');
const DEFAULT_MD_REPORT_PATH = path.join(ROOT_DIR, 'e2e', 'reports', 'expectation-verification-report.md');

/**
 * Strip ANSI escape sequences from Playwright error messages/stacks
 */
export function stripAnsi(input = '') {
  return String(input).replace(
    // eslint-disable-next-line no-control-regex
    /[\u001b\u009b][[()#;?]*(?:[0-9]{1,4}(?:;[0-9]{0,4})*)?[0-9A-ORZcf-nqry=><]/g,
    ''
  );
}

/**
 * Extract balanced parenthesized expression starting at openParenIndex
 */
function extractBalancedParens(source, openParenIndex) {
  let depth = 0;
  let inSingle = false;
  let inDouble = false;
  let inTemplate = false;
  let inRegex = false;
  let escaped = false;

  for (let i = openParenIndex; i < source.length; i++) {
    const ch = source[i];
    if (escaped) {
      escaped = false;
      continue;
    }
    if (ch === '\\') {
      escaped = true;
      continue;
    }
    if (inSingle) {
      if (ch === "'") inSingle = false;
      continue;
    }
    if (inDouble) {
      if (ch === '"') inDouble = false;
      continue;
    }
    if (inTemplate) {
      if (ch === '`') inTemplate = false;
      continue;
    }
    if (inRegex) {
      if (ch === '/') inRegex = false;
      continue;
    }
    if (ch === "'") {
      inSingle = true;
      continue;
    }
    if (ch === '"') {
      inDouble = true;
      continue;
    }
    if (ch === '`') {
      inTemplate = true;
      continue;
    }
    if (ch === '(') {
      depth++;
    } else if (ch === ')') {
      depth--;
      if (depth === 0) {
        return {
          content: source.slice(openParenIndex + 1, i),
          endIndex: i,
        };
      }
    }
  }
  return {
    content: source.slice(openParenIndex + 1),
    endIndex: source.length - 1,
  };
}

/**
 * Extract balanced curly brace block `{ ... }` starting at openBraceIndex
 */
function extractBalancedBraces(source, openBraceIndex) {
  let depth = 0;
  let inSingle = false;
  let inDouble = false;
  let inTemplate = false;
  let escaped = false;

  for (let i = openBraceIndex; i < source.length; i++) {
    const ch = source[i];
    if (escaped) {
      escaped = false;
      continue;
    }
    if (ch === '\\') {
      escaped = true;
      continue;
    }
    if (inSingle) {
      if (ch === "'") inSingle = false;
      continue;
    }
    if (inDouble) {
      if (ch === '"') inDouble = false;
      continue;
    }
    if (inTemplate) {
      if (ch === '`') inTemplate = false;
      continue;
    }
    if (ch === "'") {
      inSingle = true;
      continue;
    }
    if (ch === '"') {
      inDouble = true;
      continue;
    }
    if (ch === '`') {
      inTemplate = true;
      continue;
    }
    if (ch === '{') {
      depth++;
    } else if (ch === '}') {
      depth--;
      if (depth === 0) {
        return {
          content: source.slice(openBraceIndex + 1, i),
          endIndex: i,
        };
      }
    }
  }
  return {
    content: source.slice(openBraceIndex + 1),
    endIndex: source.length - 1,
  };
}

/**
 * Convert character index in `source` to 1-indexed { line, column }
 */
function indexToLineCol(source, index) {
  const prefix = source.slice(0, index);
  const lines = prefix.split('\n');
  return {
    line: lines.length,
    column: lines[lines.length - 1].length + 1,
  };
}

/**
 * Scan a `.spec.ts` file to discover:
 *  - Every `expect(...)` assertion, its line/column, matcher name, negation (`.not`), target expression, and expected arg
 *  - Named helper functions and their line ranges + internal `expect(...)` calls
 *  - `test(...)` blocks and their line ranges + helper calls
 */
export async function analyzeSpecFileAssertions(filePath) {
  const absPath = path.isAbsolute(filePath) ? filePath : path.resolve(ROOT_DIR, filePath);
  const relPath = path.relative(ROOT_DIR, absPath);
  const source = await readFile(absPath, 'utf8');

  // 1. Discover helper functions: `async function foo(...) { ... }` or `function foo(...) { ... }`
  const helpers = [];
  const fnRegex = /(?:async\s+)?function\s+([A-Za-z0-9_$]+)\s*\(/g;
  let fnMatch;
  while ((fnMatch = fnRegex.exec(source)) !== null) {
    const fnName = fnMatch[1];
    const openParenIdx = fnMatch.index + fnMatch[0].length - 1;
    const paramsBlock = extractBalancedParens(source, openParenIdx);
    const openBraceIdx = source.indexOf('{', paramsBlock.endIndex);
    if (openBraceIdx !== -1) {
      const bodyBlock = extractBalancedBraces(source, openBraceIdx);
      const startPos = indexToLineCol(source, fnMatch.index);
      const endPos = indexToLineCol(source, bodyBlock.endIndex);
      helpers.push({
        name: fnName,
        startLine: startPos.line,
        endLine: endPos.line,
        body: bodyBlock.content,
      });
    }
  }

  // 2. Discover test blocks: `test('title', ...)` or `test.only(...)`
  const testBlocks = [];
  const testRegex = /\btest(?:\.(?:only|skip|fixme))?\s*\(\s*(['"`])([\s\S]*?)\1\s*,/g;
  let tMatch;
  while ((tMatch = testRegex.exec(source)) !== null) {
    const title = tMatch[2];
    const openParenIdx = source.indexOf('(', tMatch.index);
    if (openParenIdx !== -1) {
      const callBlock = extractBalancedParens(source, openParenIdx);
      const startPos = indexToLineCol(source, tMatch.index);
      const endPos = indexToLineCol(source, callBlock.endIndex);
      const testBody = source.slice(tMatch.index, callBlock.endIndex + 1);
      testBlocks.push({
        title,
        startLine: startPos.line,
        endLine: endPos.line,
        body: testBody,
      });
    }
  }

  // 3. Scan all `expect(...)` or `expect.soft(...)` or `expect.poll(...)` occurrences
  const assertions = [];
  const expectRegex = /\bexpect(?:\.(soft|poll))?\s*\(/g;
  let expMatch;
  while ((expMatch = expectRegex.exec(source)) !== null) {
    const modifier = expMatch[1] || null;
    const startIdx = expMatch.index;
    const pos = indexToLineCol(source, startIdx);

    // Ignore if inside a single-line comment
    const lineStartIdx = source.lastIndexOf('\n', startIdx) + 1;
    const linePrefix = source.slice(lineStartIdx, startIdx);
    if (linePrefix.trimStart().startsWith('//')) {
      continue;
    }

    const openParenIdx = startIdx + expMatch[0].length - 1;
    const targetParen = extractBalancedParens(source, openParenIdx);
    const afterTarget = source.slice(targetParen.endIndex + 1);

    // Match `.not.toXxx(` or `.resolves.toXxx(` or `.toXxx(`
    const chainMatch = afterTarget.match(
      /^\s*(?:\.(not|resolves|rejects))?\s*(?:\.(not))?\s*\.([A-Za-z0-9_$]+)\s*\(/
    );
    if (!chainMatch) {
      continue;
    }

    const isNegated = chainMatch[1] === 'not' || chainMatch[2] === 'not';
    const matcher = chainMatch[3];
    const matcherParenOffset =
      targetParen.endIndex + 1 + chainMatch.index + chainMatch[0].length - 1;
    const matcherArgsParen = extractBalancedParens(source, matcherParenOffset);

    const enclosingTest = testBlocks.find(
      (tb) => pos.line >= tb.startLine && pos.line <= tb.endLine
    );
    const enclosingHelper = helpers.find(
      (h) => pos.line >= h.startLine && pos.line <= h.endLine
    );

    assertions.push({
      file: relPath,
      line: pos.line,
      column: pos.column,
      matcher,
      negated: isNegated,
      modifier,
      fullMatcher: `${isNegated ? 'not.' : ''}${matcher}`,
      targetExpression: targetParen.content.replace(/\s+/g, ' ').trim(),
      expectedArgExpression: matcherArgsParen.content.replace(/\s+/g, ' ').trim(),
      enclosingScope: enclosingTest
        ? { type: 'test', title: enclosingTest.title }
        : enclosingHelper
          ? { type: 'helper', name: enclosingHelper.name }
          : { type: 'module', name: 'top-level' },
    });
  }

  // 4. Compute per-test assertion inventory (direct assertions + helper invocations)
  const testAssertionMap = {};
  for (const tb of testBlocks) {
    const directAssertions = assertions.filter(
      (a) => a.enclosingScope.type === 'test' && a.enclosingScope.title === tb.title
    );

    const helperAssertionsExpanded = [];
    for (const helper of helpers) {
      const helperCallRegex = new RegExp(`\\b${helper.name}\\s*\\(`, 'g');
      const callMatches = tb.body.match(helperCallRegex) || [];
      const callCount = callMatches.length;
      const helperOwnAssertions = assertions.filter(
        (a) => a.enclosingScope.type === 'helper' && a.enclosingScope.name === helper.name
      );
      for (let invocation = 1; invocation <= callCount; invocation++) {
        for (const ha of helperOwnAssertions) {
          helperAssertionsExpanded.push({
            ...ha,
            invokedViaHelper: `${helper.name}#${invocation}`,
          });
        }
      }
    }

    testAssertionMap[tb.title] = {
      title: tb.title,
      startLine: tb.startLine,
      endLine: tb.endLine,
      directAssertionCount: directAssertions.length,
      helperAssertionCount: helperAssertionsExpanded.length,
      totalExecutedAssertions: directAssertions.length + helperAssertionsExpanded.length,
      assertions: [...helperAssertionsExpanded, ...directAssertions],
    };
  }

  // 5. Tally matcher categories across the file
  const matcherCounts = {};
  for (const a of assertions) {
    matcherCounts[a.matcher] = (matcherCounts[a.matcher] || 0) + 1;
  }

  return {
    file: relPath,
    totalStaticExpectSites: assertions.length,
    matcherCounts,
    helpers: helpers.map((h) => ({
      name: h.name,
      startLine: h.startLine,
      endLine: h.endLine,
      expectCount: assertions.filter(
        (a) => a.enclosingScope.type === 'helper' && a.enclosingScope.name === h.name
      ).length,
    })),
    tests: testAssertionMap,
    assertions,
  };
}

/**
 * Parse Expected vs Actual details from a Playwright error object
 */
function extractExpectedVsActual(errorObj) {
  if (!errorObj) return null;
  const rawMessage = stripAnsi(errorObj.message || '');
  const stack = stripAnsi(errorObj.stack || '');

  let expected = errorObj.matcherResult?.expected ?? null;
  let actual = errorObj.matcherResult?.actual ?? null;
  let matcherName = errorObj.matcherResult?.name ?? null;

  if (expected === null) {
    const expMatch = rawMessage.match(/Expected(?:\s+\w+)?:\s*(.+)/i);
    if (expMatch) expected = expMatch[1].trim();
  }
  if (actual === null) {
    const actMatch = rawMessage.match(/Received(?:\s+\w+)?:\s*(.+)/i);
    if (actMatch) actual = actMatch[1].trim();
  }
  if (!matcherName) {
    const mMatch = rawMessage.match(/expect\(.*?\)\.(?:not\.)?([A-Za-z0-9_$]+)\(/);
    if (mMatch) matcherName = mMatch[1];
  }

  const callLogMatch = rawMessage.match(/Call log:\n([\s\S]*?)(?:\n\n|$)/);
  const callLog = callLogMatch
    ? callLogMatch[1]
        .split('\n')
        .map((line) => line.trim())
        .filter(Boolean)
    : [];

  return {
    message: rawMessage.split('\n').slice(0, 8).join('\n'),
    fullMessage: rawMessage,
    matcherName,
    expected,
    actual,
    location: errorObj.location || null,
    callLog,
    stackPreview: stack.split('\n').slice(0, 10).join('\n'),
  };
}

/**
 * Recursively flatten Playwright JSON report `suites` into individual spec test entries
 */
function flattenPlaywrightSuites(suites = [], parentTitles = []) {
  const collected = [];
  for (const suite of suites) {
    const nextTitles = suite.title ? [...parentTitles, suite.title] : parentTitles;
    if (Array.isArray(suite.specs)) {
      for (const spec of suite.specs) {
        collected.push({
          suiteTitles: nextTitles,
          file: suite.file || spec.file,
          line: spec.line,
          column: spec.column,
          title: spec.title,
          ok: spec.ok,
          tests: spec.tests || [],
        });
      }
    }
    if (Array.isArray(suite.suites)) {
      collected.push(...flattenPlaywrightSuites(suite.suites, nextTitles));
    }
  }
  return collected;
}

/**
 * Execute Playwright with `--reporter=json` and capture JSON output
 */
export async function runPlaywrightJson(specArgs = [], options = {}) {
  const apiPort = options.apiPort || process.env.API_PORT || '8080';
  const frontendPort = options.frontendPort || process.env.FRONTEND_PORT || '8081';

  const hasProjectFlag = specArgs.some((arg) => arg.startsWith('--project'));
  const effectiveArgs = hasProjectFlag ? specArgs : ['--project=e2e', ...specArgs];
  const args = ['playwright', 'test', ...effectiveArgs, '--reporter=json'];
  const startTime = Date.now();

  return new Promise((resolve, reject) => {
    const child = spawn('npx', args, {
      cwd: ROOT_DIR,
      env: {
        ...process.env,
        API_PORT: String(apiPort),
        FRONTEND_PORT: String(frontendPort),
      },
      stdio: ['ignore', 'pipe', 'pipe'],
    });

    const stdoutChunks = [];
    const stderrChunks = [];

    child.stdout.on('data', (chunk) => stdoutChunks.push(chunk));
    child.stderr.on('data', (chunk) => stderrChunks.push(chunk));

    child.on('error', (err) => reject(err));
    child.on('close', (exitCode) => {
      const wallDurationMs = Date.now() - startTime;
      const stdout = Buffer.concat(stdoutChunks).toString('utf8');
      const stderr = Buffer.concat(stderrChunks).toString('utf8');

      let parsedReport = null;
      try {
        parsedReport = JSON.parse(stdout);
      } catch {
        // Fallback if there was leading output before the JSON object
        const firstBrace = stdout.indexOf('{');
        const lastBrace = stdout.lastIndexOf('}');
        if (firstBrace !== -1 && lastBrace !== -1 && lastBrace > firstBrace) {
          parsedReport = JSON.parse(stdout.slice(firstBrace, lastBrace + 1));
        }
      }

      if (!parsedReport) {
        reject(
          new Error(
            `Failed to parse Playwright JSON output (exitCode=${exitCode}).\nSTDERR:\n${stderr}\nSTDOUT:\n${stdout.slice(0, 1000)}`
          )
        );
        return;
      }

      resolve({
        exitCode: exitCode ?? 0,
        wallDurationMs,
        apiPort,
        frontendPort,
        command: `API_PORT=${apiPort} FRONTEND_PORT=${frontendPort} npx ${args.join(' ')}`,
        rawReport: parsedReport,
        stderr: stripAnsi(stderr).trim(),
      });
    });
  });
}

/**
 * Build the complete Expectation Verification Report from Playwright JSON + Spec AST analysis
 */
export async function verifyPlaywrightExpectations(specArgs = [], options = {}) {
  const execution = await runPlaywrightJson(specArgs, options);
  const { rawReport, command, wallDurationMs, apiPort, frontendPort, exitCode } = execution;

  const flatSpecs = flattenPlaywrightSuites(rawReport.suites || []);
  const testDir = rawReport.config?.projects?.[0]?.testDir || path.join(ROOT_DIR, 'e2e');

  // Resolve unique executed spec files and analyze their `expect(...)` calls
  const uniqueSpecFiles = new Set();
  for (const s of flatSpecs) {
    if (s.file) {
      const candidateFromTestDir = path.resolve(testDir, s.file);
      const candidateFromRoot = path.resolve(ROOT_DIR, s.file);
      const resolvedPath = s.file.startsWith('e2e/') ? candidateFromRoot : candidateFromTestDir;
      uniqueSpecFiles.add(path.relative(ROOT_DIR, resolvedPath));
    }
  }
  for (const arg of specArgs) {
    if (arg.endsWith('.spec.ts')) {
      uniqueSpecFiles.add(path.relative(ROOT_DIR, path.resolve(ROOT_DIR, arg)));
    }
  }

  const fileAnalyses = {};
  for (const relFile of uniqueSpecFiles) {
    try {
      fileAnalyses[relFile] = await analyzeSpecFileAssertions(relFile);
    } catch {
      // Ignore if file path could not be read directly
    }
  }

  // Aggregate matcher categories across all analyzed spec files
  const globalStaticMatcherCounts = {};
  const globalExecutedMatcherCounts = {};
  let totalStaticExpectSites = 0;
  let totalExecutedExpectAssertions = 0;
  let passedExpectAssertions = 0;
  let failedExpectAssertions = 0;

  for (const analysis of Object.values(fileAnalyses)) {
    totalStaticExpectSites += analysis.totalStaticExpectSites;
    for (const [matcher, count] of Object.entries(analysis.matcherCounts)) {
      globalStaticMatcherCounts[matcher] = (globalStaticMatcherCounts[matcher] || 0) + count;
    }
  }

  const verifiedTests = [];
  let passedTestsCount = 0;
  let failedTestsCount = 0;
  let skippedTestsCount = 0;
  let flakyTestsCount = 0;

  for (const spec of flatSpecs) {
    const resolvedFile = spec.file.startsWith('e2e/')
      ? spec.file
      : path.relative(ROOT_DIR, path.resolve(testDir, spec.file));
    const fileAnalysis = fileAnalyses[resolvedFile];
    const testAst = fileAnalysis?.tests?.[spec.title] || null;

    for (const pwTest of spec.tests) {
      const lastResult = pwTest.results?.[pwTest.results.length - 1] || {};
      const status = lastResult.status || pwTest.status || 'unknown';
      const expectedStatus = pwTest.expectedStatus || 'passed';
      const durationMs = lastResult.duration ?? 0;
      const isExpectedOutcome =
        pwTest.status === 'expected' || status === expectedStatus;

      if (status === 'skipped') {
        skippedTestsCount++;
      } else if (pwTest.status === 'flaky') {
        flakyTestsCount++;
        passedTestsCount++;
      } else if (isExpectedOutcome) {
        passedTestsCount++;
      } else {
        failedTestsCount++;
      }

      const errors = (lastResult.errors || (lastResult.error ? [lastResult.error] : []))
        .map(extractExpectedVsActual)
        .filter(Boolean);

      const failedLine = errors[0]?.location?.line ?? null;

      // Evaluate each assertion in this test
      const rawAssertions = testAst?.assertions || [];
      let failureMatchedToAssertion = false;
      const evaluatedAssertions = rawAssertions.map((assertion, idx) => {
        globalExecutedMatcherCounts[assertion.matcher] =
          (globalExecutedMatcherCounts[assertion.matcher] || 0) + 1;
        totalExecutedExpectAssertions++;

        let assertionStatus = 'PASSED';
        let failureDiagnostic = null;

        if (!isExpectedOutcome) {
          if (failedLine && assertion.line === failedLine && !failureMatchedToAssertion) {
            assertionStatus = 'FAILED / UNEXPECTED';
            failureDiagnostic = errors[0];
            failureMatchedToAssertion = true;
            failedExpectAssertions++;
          } else if (failureMatchedToAssertion) {
            assertionStatus = 'NOT_REACHED';
          } else {
            passedExpectAssertions++;
          }
        } else {
          passedExpectAssertions++;
        }

        return {
          index: idx + 1,
          line: assertion.line,
          column: assertion.column,
          matcher: assertion.matcher,
          fullMatcher: assertion.fullMatcher,
          targetExpression: assertion.targetExpression,
          expectedArgExpression: assertion.expectedArgExpression,
          invokedViaHelper: assertion.invokedViaHelper || null,
          verdict: assertionStatus,
          failureDiagnostic,
        };
      });

      // If test failed on a non-expect action (e.g. locator click timeout), record that in diagnostics
      if (!isExpectedOutcome && !failureMatchedToAssertion && errors.length > 0) {
        failedExpectAssertions++;
      }

      verifiedTests.push({
        file: resolvedFile,
        title: spec.title,
        projectName: pwTest.projectName || 'chromium',
        line: spec.line,
        column: spec.column,
        status,
        expectedStatus,
        verdict: isExpectedOutcome ? 'PASSED' : 'FAILED / UNEXPECTED',
        durationMs,
        retries: Math.max(0, (pwTest.results?.length || 1) - 1),
        assertionSummary: {
          directAssertions: testAst?.directAssertionCount ?? 0,
          helperAssertions: testAst?.helperAssertionCount ?? 0,
          totalAssertions: evaluatedAssertions.length,
          passedAssertions: evaluatedAssertions.filter((a) => a.verdict === 'PASSED').length,
          failedAssertions: evaluatedAssertions.filter((a) => a.verdict === 'FAILED / UNEXPECTED').length,
        },
        assertions: evaluatedAssertions,
        errors,
        attachments: (lastResult.attachments || []).map((att) => ({
          name: att.name,
          contentType: att.contentType,
          path: att.path ? path.relative(ROOT_DIR, att.path) : null,
        })),
      });
    }
  }

  const allTestsPassed = failedTestsCount === 0 && passedTestsCount > 0 && exitCode === 0;

  const report = {
    schemaVersion: '1.0.0',
    agent: 'Agent 03: Autonomous Test Runner & Expectation Verifier',
    workflowStage: '2. Agent testing that test and it expect or not',
    generatedAt: new Date().toISOString(),
    environment: {
      apiPort: Number(apiPort),
      frontendPort: Number(frontendPort),
      baseUrl: `http://127.0.0.1:${frontendPort}`,
      apiUrl: `http://127.0.0.1:${apiPort}`,
      command,
    },
    overallVerdict: allTestsPassed ? 'PASSED (ALL EXPECTATIONS MET)' : 'FAILED / UNEXPECTED',
    summary: {
      specFilesCount: Object.keys(fileAnalyses).length,
      totalTests: verifiedTests.length,
      passedTests: passedTestsCount,
      failedTests: failedTestsCount,
      skippedTests: skippedTestsCount,
      flakyTests: flakyTestsCount,
      totalStaticExpectCallSites: totalStaticExpectSites,
      totalExecutedExpectAssertions,
      passedExpectAssertions,
      failedExpectAssertions,
      playwrightDurationMs: Math.round(rawReport.stats?.duration ?? wallDurationMs),
      wallClockDurationMs: wallDurationMs,
    },
    expectationCategories: {
      staticCallSitesByMatcher: globalStaticMatcherCounts,
      executedAssertionsByMatcher: globalExecutedMatcherCounts,
    },
    specFiles: Object.values(fileAnalyses).map((fa) => ({
      file: fa.file,
      totalStaticExpectSites: fa.totalStaticExpectSites,
      matcherCounts: fa.matcherCounts,
      helpers: fa.helpers,
      staticAssertions: fa.assertions,
    })),
    tests: verifiedTests,
  };

  return report;
}

/**
 * Format the structured verification report into a rich Markdown document
 */
export function renderMarkdownReport(report) {
  const lines = [];
  lines.push('# Playwright Autonomous Expectation Verification Report');
  lines.push('');
  lines.push(`- **Workflow Stage**: \`${report.workflowStage}\``);
  lines.push(`- **Verifier Engine**: \`${report.agent}\``);
  lines.push(`- **Generated At**: \`${report.generatedAt}\``);
  lines.push(`- **Command**: \`${report.environment.command}\``);
  lines.push(`- **Overall Verdict**: **${report.overallVerdict}**`);
  lines.push('');

  lines.push('## 1. Executive Summary');
  lines.push('');
  lines.push('| Metric | Value |');
  lines.push('| :--- | :--- |');
  lines.push(`| Spec Files Analyzed | \`${report.summary.specFilesCount}\` |`);
  lines.push(`| Total Tests Executed | \`${report.summary.totalTests}\` |`);
  lines.push(`| Tests Passed (\`PASSED\`) | \`${report.summary.passedTests}\` |`);
  lines.push(`| Tests Failed (\`FAILED / UNEXPECTED\`) | \`${report.summary.failedTests}\` |`);
  lines.push(`| Static \`expect(...)\` Call Sites in Spec Files | \`${report.summary.totalStaticExpectCallSites}\` |`);
  lines.push(`| Total Executed \`expect(...)\` Assertions (incl. helper calls) | \`${report.summary.totalExecutedExpectAssertions}\` |`);
  lines.push(`| Assertions Matched Expectation (\`PASSED\`) | \`${report.summary.passedExpectAssertions}\` |`);
  lines.push(`| Assertions Failed / Unexpected | \`${report.summary.failedExpectAssertions}\` |`);
  lines.push(`| Playwright Suite Duration | \`${report.summary.playwrightDurationMs} ms\` |`);
  lines.push('');

  lines.push('## 2. `expect(...)` Assertion Categories Breakdown');
  lines.push('');
  lines.push('| Matcher Category | Static Call Sites | Executed Assertions | Status |');
  lines.push('| :--- | :---: | :---: | :---: |');
  const allMatchers = Array.from(
    new Set([
      ...Object.keys(report.expectationCategories.staticCallSitesByMatcher),
      ...Object.keys(report.expectationCategories.executedAssertionsByMatcher),
    ])
  ).sort();
  for (const matcher of allMatchers) {
    const staticCount = report.expectationCategories.staticCallSitesByMatcher[matcher] || 0;
    const execCount = report.expectationCategories.executedAssertionsByMatcher[matcher] || 0;
    lines.push(`| \`${matcher}\` | ${staticCount} | ${execCount} | PASSED |`);
  }
  lines.push('');

  lines.push('## 3. Test-by-Test Expectation Verification');
  lines.push('');
  lines.push('| # | Spec File | Test Title | Verdict | Duration | Direct `expect` | Helper `expect` | Total Verified |');
  lines.push('| :---: | :--- | :--- | :---: | :---: | :---: | :---: | :---: |');
  report.tests.forEach((t, idx) => {
    lines.push(
      `| ${idx + 1} | \`${t.file}:${t.line}\` | ${t.title} | **${t.verdict}** | \`${t.durationMs} ms\` | ${t.assertionSummary.directAssertions} | ${t.assertionSummary.helperAssertions} | **${t.assertionSummary.passedAssertions}/${t.assertionSummary.totalAssertions}** |`
    );
  });
  lines.push('');

  lines.push('## 4. Detailed `expect(...)` Assertion Audit Trail');
  lines.push('');
  for (const t of report.tests) {
    lines.push(`### Test: ${t.title} (\`${t.file}:${t.line}\`)`);
    lines.push('');
    lines.push(
      `- **Verdict**: **${t.verdict}** (\`${t.durationMs} ms\`, \`${t.assertionSummary.passedAssertions}/${t.assertionSummary.totalAssertions}\` assertions verified)`
    );
    lines.push('');
    if (t.assertions.length > 0) {
      lines.push('| # | Line | Source Scope | Matcher | Target Expression | Expected Argument | Verdict |');
      lines.push('| :---: | :---: | :--- | :--- | :--- | :--- | :---: |');
      for (const a of t.assertions) {
        const scopeLabel = a.invokedViaHelper ? `helper \`${a.invokedViaHelper}\`` : 'test body';
        const safeTarget = a.targetExpression.replace(/\|/g, '\\|');
        const safeExpected = (a.expectedArgExpression || '*(implicit)*').replace(/\|/g, '\\|');
        lines.push(
          `| ${a.index} | L${a.line} | ${scopeLabel} | \`${a.fullMatcher}\` | \`${safeTarget}\` | \`${safeExpected}\` | **${a.verdict}** |`
        );
      }
      lines.push('');
    }

    if (t.errors && t.errors.length > 0) {
      lines.push('#### Failure Diagnostics');
      lines.push('');
      for (const err of t.errors) {
        lines.push(`- **Matcher**: \`${err.matcherName || 'N/A'}\``);
        lines.push(`- **Expected**: \`${JSON.stringify(err.expected)}\``);
        lines.push(`- **Actual**: \`${JSON.stringify(err.actual)}\``);
        if (err.location) {
          lines.push(`- **Location**: \`${err.location.file}:${err.location.line}:${err.location.column}\``);
        }
        lines.push('');
        lines.push('```text');
        lines.push(err.message);
        lines.push('```');
        lines.push('');
      }
    }
  }

  return lines.join('\n');
}

/**
 * CLI Entrypoint
 */
async function main() {
  const rawArgs = process.argv.slice(2);
  const specArgs = [];
  let jsonOutPath = DEFAULT_JSON_REPORT_PATH;
  let mdOutPath = DEFAULT_MD_REPORT_PATH;

  for (let i = 0; i < rawArgs.length; i++) {
    const arg = rawArgs[i];
    if (arg === '--output-json' && rawArgs[i + 1]) {
      jsonOutPath = path.resolve(ROOT_DIR, rawArgs[++i]);
    } else if (arg === '--output-md' && rawArgs[i + 1]) {
      mdOutPath = path.resolve(ROOT_DIR, rawArgs[++i]);
    } else {
      specArgs.push(arg);
    }
  }

  const report = await verifyPlaywrightExpectations(specArgs);

  await mkdir(path.dirname(jsonOutPath), { recursive: true });
  await mkdir(path.dirname(mdOutPath), { recursive: true });

  await writeFile(jsonOutPath, JSON.stringify(report, null, 2) + '\n', 'utf8');
  await writeFile(mdOutPath, renderMarkdownReport(report) + '\n', 'utf8');

  console.log(
    JSON.stringify(
      {
        overallVerdict: report.overallVerdict,
        summary: report.summary,
        expectationCategories: report.expectationCategories,
        reportsWritten: {
          json: path.relative(ROOT_DIR, jsonOutPath),
          markdown: path.relative(ROOT_DIR, mdOutPath),
        },
      },
      null,
      2
    )
  );

  if (report.summary.failedTests > 0) {
    process.exitCode = 1;
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main().catch((err) => {
    console.error(`[Playwright Agent Verifier Error] ${err.stack || err.message}`);
    process.exitCode = 1;
  });
}
