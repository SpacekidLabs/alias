#!/usr/bin/python3
"""Make target/bundled/ALIAS.component (the AU) from the library `cargo xtask bundle` built.

    cargo xtask bundle alias --release && scripts/bundle-au.py [library] [out.component]

By default it takes target/release/libalias.dylib and writes target/bundled/ALIAS.component;
scripts/make-pkg.sh passes the universal binary from ALIAS.clap instead. The same library carries the AUv2 entry point (clap-wrapper, see src/lib.rs). Does not install.
Signed ad hoc, like the VST3 and CLAP.
"""
import pathlib, plistlib, re, shutil, subprocess, sys

root = pathlib.Path(__file__).resolve().parent.parent
version = re.search(r'^version = "(.*)"', (root / 'Cargo.toml').read_text(), re.M).group(1)
lib = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else root / 'target' / 'release' / 'libalias.dylib'
out = pathlib.Path(sys.argv[2]) if len(sys.argv) > 2 else root / 'target' / 'bundled' / 'ALIAS.component'

shutil.rmtree(out, ignore_errors=True)
(out / 'Contents' / 'MacOS').mkdir(parents=True)
# The VST3 and CLAP are this same library, so they carry the AU's window class too. macOS keeps one class
# of each name per app: with the VST3 loaded first, the host found that one, not ours, and the AU had no
# window. So the AU's copy gets a name of its own, of the same length.
code = lib.read_bytes()
shared, own = b'wrapAsAUV2_cocoaUI_', b'wrapInAUV2_cocoaUI_'
assert len(shared) == len(own) and code.count(shared), 'the AU window class is not where it was: see vendor/clap-wrapper/build.rs'
binary = out / 'Contents' / 'MacOS' / 'ALIAS'
shutil.copy2(lib, binary)
binary.write_bytes(code.replace(shared, own))
major, minor, patch = (int(n) for n in version.split('.'))
info = dict(
    CFBundleDevelopmentRegion='English', CFBundleIdentifier='com.spacekidlabs.alias.component',
    CFBundleName='ALIAS', CFBundleDisplayName='ALIAS', CFBundleExecutable='ALIAS',
    CFBundlePackageType='BNDL', CFBundleShortVersionString=version, CFBundleVersion=version,
    NSHighResolutionCapable=True, LSMinimumSystemVersion='11.0',
    AudioComponents=[dict(
        name='SpaceKidLabs: ALIAS', description='Synth made by aliasing on purpose',
        factoryFunction='GetPluginFactoryAUV2', type='aumu', subtype='Alis', manufacturer='SpKL',
        version=major * 65536 + minor * 256 + patch, sandboxSafe=True)],
)
with (out / 'Contents' / 'Info.plist').open('wb') as f:
    plistlib.dump(info, f)
(out / 'Contents' / 'PkgInfo').write_text('BNDL????')
subprocess.run(['codesign', '--force', '--sign', '-', str(out)], check=True)
print(f'Created an AU bundle at {out}')
