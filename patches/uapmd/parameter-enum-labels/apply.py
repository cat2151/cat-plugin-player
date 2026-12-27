"""Compose the stepped-label repair after parameter-automation, without editing inputs."""
import importlib.util
from pathlib import Path
import re
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
NAME = 'PluginInstanceCLAP.Parameters.cpp'
SCAN = re.compile(r'^ {16}if \(isEnum\) \{\n.*?^ {16}\}\n', re.M | re.S)
REPLACEMENT = '''                // parameter-enum-labels: no reader of enums(); text is formatted on demand.
'''


def rewrite(text):
    scans = SCAN.findall(text)
    if len(scans) != 1:
        raise ValueError(f'expected exactly one label scan, found {len(scans)}')
    if scans[0].count('paramsValueToText(') != 1 or 'enums.emplace_back(' not in scans[0]:
        raise ValueError('the isEnum block is not the label scan')
    text = SCAN.sub(lambda _: REPLACEMENT, text)
    if text.count('paramsValueToText(') != 1 or text.count('std::vector<ParameterEnumeration> enums{};') != 1:
        raise ValueError('expected only valueToString to format text, and an empty enums list')
    return text


def generate(source, note, state, composed, output):
    source, note, state, composed, output = map(
        lambda p: Path(p).resolve(), (source, note, state, composed, output))
    target = composed / 'clap' / NAME
    try:
        if any(output == p or p in output.parents for p in (source, note, state, composed)):
            raise ValueError('output must be outside input directories')
        spec = importlib.util.spec_from_file_location('parameter_automation', HERE.parent/'parameter-automation/apply.py')
        automation = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(automation)
        with tempfile.TemporaryDirectory(prefix='parameter-enum-validation-') as temp:
            expected = Path(temp).resolve()
            automation.generate(source, note, state, expected)
            text = target.read_text(encoding='utf-8')
            wanted = (expected/'clap'/NAME).read_text(encoding='utf-8')
            if text != wanted.replace(expected.as_posix(), composed.as_posix()):
                raise ValueError(f'composed {NAME} differs from parameter-automation output')
        text = rewrite(text)
        output.mkdir(parents=True, exist_ok=True)
        result = output / NAME
        if not result.exists() or result.read_text(encoding='utf-8') != text:
            result.write_text(text, encoding='utf-8', newline='\n')
        return result
    except (OSError, ValueError, RuntimeError) as error:
        revision = subprocess.run(['git', '-C', str(source), 'rev-parse', 'HEAD'],
                                  capture_output=True, text=True).stdout.strip() or 'unknown'
        raise RuntimeError(f'[parameter-enum-labels] NOT applied; target: {target}; '
                           f'condition: {error}; UAPMD revision: {revision}; instructions: {HERE/"README.md"}') from error


if __name__ == '__main__':
    try:
        print(generate(*sys.argv[1:]))
    except RuntimeError as error:
        sys.exit(str(error))
