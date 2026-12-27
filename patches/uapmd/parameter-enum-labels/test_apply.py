"""Composition, drift rejection, and idempotence; all scratch files outside the repo."""
import importlib.util
from pathlib import Path
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
spec = importlib.util.spec_from_file_location('labels_repair', HERE/'apply.py')
repair = importlib.util.module_from_spec(spec)
spec.loader.exec_module(repair)
source = ROOT.parent/'uapmd/source/remidy/src'
note = ROOT/'target/shim/generated/clap-note-dialect'
state = ROOT/'target/shim/generated/clap-state-load-error'
composed = ROOT/'target/shim/generated/parameter-automation'
original = (composed/'clap'/repair.NAME).read_bytes()


def rejected(text):
    try:
        repair.rewrite(text)
    except ValueError:
        return True
    return False


with tempfile.TemporaryDirectory() as temp:
    work = Path(temp)
    result = repair.generate(source, note, state, composed, work/'out')
    text = result.read_text(encoding='utf-8')
    listing, rest = text.split('::populateParameterList(bool force)', 1)[1].split('::broadcastAllParameterValues()', 1)
    assert 'paramsValueToText(' not in listing and 'paramsGetInfo(' in listing
    assert 'bool isEnum =' in listing and 'isEnum,\n' in listing, 'the discrete flag was lost'
    assert 'paramsValueToText(' in rest.split('::valueToString(', 1)[1]
    stamp = result.stat().st_mtime_ns
    assert repair.generate(source, note, state, composed, work/'out') == result
    assert result.stat().st_mtime_ns == stamp
    assert (composed/'clap'/repair.NAME).read_bytes() == original

    before = original.decode().replace('\r\n', '\n')
    scan = repair.SCAN.search(before)[0]
    assert rejected(before.replace(scan, '')), 'missing scan accepted'
    assert rejected(before.replace(scan, scan * 2)), 'duplicate scan accepted'
    assert rejected(before.replace(scan, scan.replace('paramsValueToText(', 'otherCall('))), 'changed scan accepted'

    bad = work/'bad/clap'/repair.NAME
    bad.parent.mkdir(parents=True)
    bad.write_text(before + '// unexpected drift\n', encoding='utf-8')
    try:
        repair.generate(source, note, state, bad.parent.parent, work/'bad-out')
    except RuntimeError as error:
        assert all(word in str(error) for word in ['parameter-enum-labels', repair.NAME, 'revision:', 'README.md'])
        assert not (work/'bad-out').exists()
    else:
        raise AssertionError('composed drift accepted')
    # read_text normalizes CRLF; an unchanged Windows checkout is valid.
    moved = before.replace(composed.as_posix(), bad.parent.parent.resolve().as_posix())
    bad.write_bytes(moved.replace('\n', '\r\n').encode())
    repair.generate(source, note, state, bad.parent.parent, work/'crlf-out')
print('parameter-enum-labels composition/discrete/on-demand text/drift/idempotence PASS')
