"""Device-free: listing and preparing format no text, which stays available on demand.
Arguments: uapmd_shim.dll parameter_labels_fixture.clap"""
import ctypes as c
import importlib.util
from pathlib import Path
import sys
import time

sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location(
    'automation_abi', Path(__file__).resolve().parent.parent / 'parameter-automation/test_abi.py')
abi = importlib.util.module_from_spec(spec)
spec.loader.exec_module(abi)


def test(dll_path, clap_path):
    dll = c.CDLL(str(Path(dll_path).resolve()))
    P, I, U, S = c.c_void_p, c.c_int32, c.c_uint32, c.c_char_p
    WAKE, DONE = c.CFUNCTYPE(None, P), c.CFUNCTYPE(None, P, I, S)
    for name, args, result in [
        ('uh_create', [WAKE, P], P), ('uh_destroy', [P], None), ('uh_pump', [P], None),
        ('uh_restore_plugin', [P, S, S, S, S, S], I),
        ('uh_instance_create', [P, I, U, U, DONE, P], None), ('uh_instance_destroy', [P, I], None),
        ('uh_parameter_count', [P, I], I),
        ('uh_parameter_metadata', [P, I, U, c.POINTER(abi.Info)], I),
        ('uh_parameter_text', [P, I, c.POINTER(abi.Value), P, I], I),
        ('uh_processor_create', [P, I, U, U], P), ('uh_processor_destroy', [P], None),
        ('uh_processor_prepare_parameters', [P], I),
    ]:
        fn = getattr(dll, name)
        fn.argtypes, fn.restype = args, result
    reads = c.CDLL(str(Path(clap_path).resolve())).labels_fixture_text_reads
    reads.argtypes, reads.restype = [], c.c_uint64
    wake = WAKE(lambda _: None)
    host = dll.uh_create(wake, None)
    assert host
    instance, processor = -1, None
    try:
        plugin = dll.uh_restore_plugin(host, b'CLAP', b'cat.test.labels', b'Labels fixture',
                                       b'cat test', str(Path(clap_path).resolve()).encode())
        assert plugin >= 0
        done = []
        callback = DONE(lambda _, created, error: done.append((created, error)))
        dll.uh_instance_create(host, plugin, 48000, 64, callback, None)
        deadline = time.monotonic() + 20
        while not done:
            assert time.monotonic() < deadline, 'creation timeout'
            dll.uh_pump(host)
            time.sleep(.001)
        instance, error = done[0]
        assert instance >= 0 and not error, error
        processor = dll.uh_processor_create(host, instance, 48000, 64)
        assert processor and dll.uh_processor_prepare_parameters(processor) == 0
        assert dll.uh_parameter_count(host, instance) == 3
        metadata = [abi.Info() for _ in range(3)]
        for index, info in enumerate(metadata):
            assert dll.uh_parameter_metadata(host, instance, index, c.byref(info)) == 0
        assert reads() == 0, f'listing formatted {reads()} texts'
        # Stepped and enum parameters are still discrete, hence not eligible.
        assert [p.eligible for p in metadata] == [1, 0, 0]
        assert [(p.minimum, p.maximum) for p in metadata] == [(0, 1), (0, 4), (0, 4)]
        for index, want in [(0, b'label 11/0.50'), (1, b'label 12/0.50'), (2, b'label 13/0.50')]:
            value = abi.Value(metadata[index].generation, metadata[index].revision, index, .5)
            text = c.create_string_buffer(256)
            assert dll.uh_parameter_text(host, instance, c.byref(value), text, len(text)) == 0
            assert text.value == want, text.value
        assert reads() == 3
    finally:
        if processor:
            dll.uh_processor_destroy(processor)
        if instance >= 0:
            dll.uh_instance_destroy(host, instance)
        dll.uh_destroy(host)
    print('parameter-enum-labels listing/eligibility/on-demand text PASS', flush=True)


if __name__ == '__main__':
    test(*sys.argv[1:])
