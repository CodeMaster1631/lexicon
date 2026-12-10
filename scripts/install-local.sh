#!/usr/bin/env bash
set -euo pipefail

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
id=io.github.example.Lexicon
mode=install
if [[ ${1-} == --uninstall ]]; then
    mode=uninstall
    shift
fi

fail() {
    printf '%s\n' "$*" >&2
    exit 1
}

(( $# <= 1 )) || fail "Usage: $0 [absolute-prefix]"
prefix=${1:-"$HOME/.local"}
# The D-Bus Exec parser takes this path literally with no quoting or expansion.
[[ $prefix =~ ^/[A-Za-z0-9_./-]+$ ]] || fail "Use an absolute prefix without spaces or shell punctuation."
prefix=${prefix%/}
stage=${DESTDIR:-}
if [[ -n $stage ]]; then
    [[ $stage == /* && $# == 1 ]] || fail "DESTDIR needs an absolute path and an explicit prefix."
fi
data_home=$prefix/share
if (( $# == 0 )) && [[ ${XDG_DATA_HOME:-} == /* ]]; then
    data_home=$XDG_DATA_HOME
fi

bindir=$prefix/bin
runner=$stage$bindir/lexicon-runner
app=$stage$bindir/lexicon
metadata=$stage$data_home/krunner/dbusplugins/$id.Runner.desktop
activation=$stage$data_home/dbus-1/services/$id.Runner.service
launcher=$stage$data_home/applications/$id.desktop
dictionary=$stage$data_home/lexicon/dictionary.sqlite
license_dir=$stage$data_home/lexicon/licenses
licenses=("$license_dir/Open-English-WordNet-LICENSE.txt" "$license_dir/WNDB_License.txt")
manifest=$stage$data_home/lexicon/local-install.sha256
legacy_manifest=$stage$data_home/lexicon/phase0-install.sha256
files=("$runner" "$app" "$metadata" "$activation" "$launcher")
if [[ $mode == uninstall && ! -e $manifest && ! -L $manifest && ( -e $legacy_manifest || -L $legacy_manifest ) ]]; then
    manifest=$legacy_manifest
else
    files+=("$dictionary" "${licenses[@]}")
fi

checksum() {
    sha256sum < "$1" | cut -d ' ' -f 1
}

if [[ $mode == uninstall && ! -e $manifest && ! -L $manifest ]]; then
    printf 'No Lexicon installation recorded at %s\n' "$manifest"
    exit 0
fi

mkdir -p -- "$(dirname -- "$manifest")"
lock=$manifest.lock
mkdir -- "$lock" || fail "Another install or uninstall is using $manifest"
created=()
temporary=
cleanup() {
    if [[ ${#created[@]} -gt 0 ]]; then
        rm -f -- "${created[@]}"
    fi
    if [[ -n $temporary ]]; then
        rm -f -- "$temporary"
    fi
    rm -f -- "$lock/entry" "$lock/hashes"
    rmdir -- "$lock"
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM

if [[ $mode == uninstall ]]; then
    [[ -f $manifest && ! -L $manifest ]] || fail "Invalid installation manifest: $manifest"
    mapfile -t hashes < "$manifest"
    [[ ${#hashes[@]} == ${#files[@]} ]] || fail "Invalid installation manifest: $manifest"
    for i in "${!files[@]}"; do
        path=${files[i]}
        if [[ -e $path || -L $path ]]; then
            [[ -f $path && ! -L $path && $(checksum "$path") == "${hashes[i]}" ]] ||
                fail "Installed file has changed: $path"
        fi
    done
    rm -f -- "${files[@]}" "$manifest"
    printf 'Uninstalled Lexicon.\n'
    exit 0
fi

for path in "${files[@]}" "$manifest" "$legacy_manifest"; do
    [[ ! -e $path && ! -L $path ]] || fail "Installation destination already exists: $path"
done
bin_dir=${LEXICON_BIN_DIR:-"$root/target/debug"}
for binary in lexicon-runner lexicon-app lexicon-import; do
    [[ -f $bin_dir/$binary && -x $bin_dir/$binary ]] ||
        fail "Missing $bin_dir/$binary. Run cargo build --locked --workspace first."
done
dictionary_source=${LEXICON_DATABASE_FILE:-"$root/target/phase1-source/dictionary.sqlite"}
[[ -f $dictionary_source ]] || fail "Missing dictionary: $dictionary_source. See docs/development.md for the import command."
"$bin_dir/lexicon-import" check --database "$dictionary_source"

# Link a complete temporary file into place without overwriting an existing path.
publish() {
    local path=$1 permissions=$2
    mkdir -p -- "$(dirname -- "$path")"
    temporary=$(mktemp -- "$path.XXXXXXXX")
    cat > "$temporary"
    chmod "$permissions" "$temporary"
    ln -T -- "$temporary" "$path"
    created+=("$path")
    rm -- "$temporary"
    temporary=
}

publish "$runner" 755 < "$bin_dir/lexicon-runner"
publish "$app" 755 < "$bin_dir/lexicon-app"
publish "$dictionary" 644 < "$dictionary_source"
for license in "${licenses[@]}"; do
    publish "$license" 644 < "$root/data/licenses/${license##*/}"
done
publish "$metadata" 644 < "$root/packaging/$id.Runner.desktop"
for entry in "$activation" "$launcher"; do
    sed "s|@FULL_BINDIR@|$bindir|g" "$root/packaging/${entry##*/}.in" > "$lock/entry"
    publish "$entry" 644 < "$lock/entry"
    rm -- "$lock/entry"
done
for path in "${files[@]}"; do
    checksum "$path"
done > "$lock/hashes"
publish "$manifest" 644 < "$lock/hashes"
rm -- "$lock/hashes"
created=()
printf 'Installed Lexicon under %s and %s.\n' "$stage$bindir" "$stage$data_home"
