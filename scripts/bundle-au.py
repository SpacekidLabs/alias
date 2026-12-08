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
shutil.copy2(lib, out / 'Contents' / 'MacOS' / 'ALIAS')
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
