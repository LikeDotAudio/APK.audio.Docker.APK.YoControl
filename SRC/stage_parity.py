#!/usr/bin/env python3
# Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
# MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
"""Hold each APK:Yo stage's two halves to each other.

Every stage folder ships a `mod.rs` and a `handler.py` for the same stage. The
Rust half is what the container runs; the Python half is the readable statement
of the same contract. Until this file existed the agreement was held by a
SENTENCE — stage 5's README says the two "agree on TOOLS, on BUS_PREFIX and on
what counts as an error" — and a sentence cannot fail. A tool added to one half
and not the other yields an orchestrator that plans a tool the executor refuses,
the refusal is correct, and nothing looks broken until a user's intent quietly
stops doing anything. PLAN-933.01.

`mod.rs` IS CANONICAL. It is the half that runs, so where the two disagree the
Python half is what is wrong, and the fix is to move Python to Rust rather than
to pick whichever reads better.

What is compared is what BOTH halves declare, by name — this file holds no
per-stage table, so a stage that grows a shared constant is covered the day it
is spelled the same on both sides, and a stage that declares none is REPORTED
rather than failed. Comparing only the intersection is deliberate: each half
legitimately has private helpers the other does not need, and a checker that
demanded symmetry would be a checker nobody could keep green.

    python3 "APK:DOCKERS/APK:Yo/SRC/stage_parity.py"          # exit 1 on a mismatch
    python3 "APK:DOCKERS/APK:Yo/SRC/stage_parity.py" --quiet  # only the failures
    python3 "APK:DOCKERS/APK:Yo/SRC/stage_parity.py" --self-tests   # + run each handler.py

AND IT RUNS THE PYTHON HALVES, with `--self-tests`. Constant parity is not
behaviour parity: two halves can agree on every name and still route a turn
differently, which is why each `handler.py` carries a `_self_test()` mirroring
its `mod.rs` `#[cfg(test)]` block. Three of the six had none and exited 0 saying
nothing -- indistinguishable from a suite that passed, which is the shape of
gate PLAN-945.01 was carved about. A handler that prints nothing at all is
REPORTED HERE AS SILENT rather than counted as a pass, because that is exactly
the state this flag exists to make visible.
"""

import ast
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))

# `_` between digit groups is legal in both languages; Rust also suffixes a
# literal with its type (`5.0f32`). Both are stripped before comparing.
_RUST_STRING = re.compile(
    r'^\s*(?:pub\s+)?const\s+([A-Z0-9_]+)\s*:\s*&\'?\w*\s*str\s*=\s*"((?:[^"\\]|\\.)*)"\s*;',
    re.M)
_RUST_NUMBER = re.compile(
    r'^\s*(?:pub\s+)?const\s+([A-Z0-9_]+)\s*:\s*(?:f32|f64|u\d+|i\d+|usize|isize)\s*=\s*'
    r'([-0-9_.eE]+)(?:f32|f64|u\d+|i\d+|usize|isize)?\s*;', re.M)
_RUST_SLICE = re.compile(
    r'^\s*(?:pub\s+)?const\s+([A-Z0-9_]+)\s*:\s*&\[&\'?\w*\s*str\]\s*=\s*&\[(.*?)\]\s*;',
    re.M | re.S)
_RUST_ITEM = re.compile(r'"((?:[^"\\]|\\.)*)"|([A-Z][A-Z0-9_]*)')


def _unescape(text):
    """The escapes both languages spell the same way. Anything else is left be."""
    return text.replace('\\n', '\n').replace('\\t', '\t').replace('\\"', '"').replace('\\\\', '\\')


def rust_constants(path):
    """Name -> value for the `const` declarations `mod.rs` states, pub or not.

    Private ones count: stage 5's siren clamp is `const`, not `pub const`, and it
    is exactly the kind of number that drifts unnoticed because no other module
    can see it.
    """
    source = open(path, encoding='utf-8').read()
    values = {}
    for name, raw in _RUST_STRING.findall(source):
        values[name] = _unescape(raw)
    for name, raw in _RUST_NUMBER.findall(source):
        text = raw.replace('_', '')
        values[name] = float(text) if ('.' in text or 'e' in text or 'E' in text) else int(text)
    for name, body in _RUST_SLICE.findall(source):
        items = []
        for literal, identifier in _RUST_ITEM.findall(body):
            # An entry is either a literal or a const declared above it. An
            # unresolvable identifier is left as the identifier, which will not
            # equal the Python side's value and so shows up as the mismatch it is
            # rather than as silence.
            items.append(_unescape(literal) if literal else values.get(identifier, identifier))
        values[name] = tuple(items)
    return values


def python_constants(path):
    """Name -> value for the module-level literals `handler.py` states.

    Parsed, not imported: importing runs the module, and a checker that needs a
    stage's dependencies installed is one that stops being run.
    """
    tree = ast.parse(open(path, encoding='utf-8').read(), filename=path)
    values = {}
    for node in tree.body:
        if not isinstance(node, ast.Assign) or len(node.targets) != 1:
            continue
        target = node.targets[0]
        if not isinstance(target, ast.Name) or not target.id.isupper():
            continue
        try:
            values[target.id] = _literal(node.value, values)
        except ValueError:
            continue  # a computed constant is not something to compare
    return values


def _literal(node, known):
    """One value, resolving a bare name against the constants declared above it."""
    if isinstance(node, ast.Constant):
        return node.value
    if isinstance(node, ast.Name) and node.id in known:
        return known[node.id]
    if isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.USub):
        return -_literal(node.operand, known)
    if isinstance(node, (ast.Tuple, ast.List)):
        return tuple(_literal(e, known) for e in node.elts)
    if isinstance(node, ast.Dict):
        return {_literal(k, known): _literal(v, known) for k, v in zip(node.keys, node.values)}
    raise ValueError('not a literal')


def rust_registry(path):
    """Stage 5's intent -> tool map, which is a function body rather than a const.

    `ToolExecutor::registry()` builds a `HashMap::from([...])` and the Python half
    spells the same map as `REGISTRY`. It is the one shared declaration that is
    not a `const` on the Rust side, so it is read specially — and returning None
    when the shape is not found means a stage without one is simply not compared,
    not falsely reported as agreeing.
    """
    source = open(path, encoding='utf-8').read()
    match = re.search(r'fn\s+registry\s*\([^)]*\)[^{]*\{\s*HashMap::from\(\[(.*?)\]\)', source,
                      re.S)
    if not match:
        return None
    pairs = re.findall(
        r'\(\s*"((?:[^"\\]|\\.)*)"\s*\.to_string\(\)\s*,\s*([A-Z][A-Z0-9_]*|"(?:[^"\\]|\\.)*")'
        r'\s*(?:\.to_string\(\))?\s*\)', match.group(1))
    constants = rust_constants(path)
    out = {}
    for key, value in pairs:
        out[_unescape(key)] = (_unescape(value[1:-1]) if value.startswith('"')
                               else constants.get(value, value))
    return out


def compare(stage_dir):
    """Returns (failures, note) for one stage folder."""
    rust_path = os.path.join(stage_dir, 'mod.rs')
    python_path = os.path.join(stage_dir, 'handler.py')
    if not (os.path.isfile(rust_path) and os.path.isfile(python_path)):
        return [], 'no mod.rs/handler.py pair'

    rust = rust_constants(rust_path)
    python = python_constants(python_path)

    registry = rust_registry(rust_path)
    if registry is not None and 'REGISTRY' in python:
        rust['REGISTRY'] = registry

    shared = sorted(set(rust) & set(python))
    if not shared:
        return [], 'declares no constant both halves name — nothing to compare'

    failures = []
    for name in shared:
        if rust[name] != python[name]:
            failures.append('%s: mod.rs says %r, handler.py says %r' % (name, rust[name],
                                                                       python[name]))
    return failures, '%d shared constant(s) compared' % len(shared)


def run_self_test(folder):
    """Run one stage's `handler.py` as `__main__`. Returns (ok, note).

    A CHILD PROCESS AND NOT AN IMPORT. The six handlers are six modules all
    called `handler`, sitting in folders whose names begin with a digit -- not
    importable side by side without rewriting `sys.modules` between them, which
    is a trick a checker should not be doing. `python3 handler.py` is also the
    exact command the file's own `__main__` guard is written for, so this runs
    what a person running it would run.
    """
    path = os.path.join(folder, 'handler.py')
    if not os.path.exists(path):
        return True, 'no handler.py'
    proc = subprocess.run([sys.executable, path], cwd=folder,
                          capture_output=True, text=True)
    out = (proc.stdout + proc.stderr).strip()
    if proc.returncode != 0:
        return False, out or ('exit %d with no output' % proc.returncode)
    if not out:
        # Exit 0 with nothing said is the defect, not the pass.
        return False, 'ran and asserted nothing -- give it a `_self_test()`'
    return True, out.splitlines()[-1]


def main(argv):
    quiet = '--quiet' in argv
    self_tests = '--self-tests' in argv
    stages = sorted(d for d in os.listdir(HERE)
                    if os.path.isdir(os.path.join(HERE, d)) and re.match(r'^\d\d_', d))
    if not stages:
        print('no stage folders under %s' % HERE, file=sys.stderr)
        return 1

    failed = 0
    for stage in stages:
        failures, note = compare(os.path.join(HERE, stage))
        if failures:
            failed += 1
            print('FAIL %s' % stage)
            for line in failures:
                print('       %s' % line)
        elif not quiet:
            print('ok   %-45s %s' % (stage, note))

    silent = 0
    if self_tests:
        if not quiet:
            print()
        for stage in stages:
            ok, note = run_self_test(os.path.join(HERE, stage))
            if ok:
                if not quiet:
                    print('ok   %-45s %s' % (stage, note))
            else:
                silent += 1
                print('FAIL %s' % stage)
                for line in note.splitlines():
                    print('       %s' % line)

    if failed:
        print('\n%d stage(s) disagree. mod.rs is canonical: move handler.py to it.'
              % failed, file=sys.stderr)
    if silent:
        print('\n%d handler.py self-test(s) failed or said nothing.' % silent, file=sys.stderr)
    if failed or silent:
        return 1
    if not quiet:
        print('\n%d stage(s) checked, no disagreement%s.'
              % (len(stages), ' and every self-test ran' if self_tests else ''))
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
