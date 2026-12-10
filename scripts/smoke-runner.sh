#!/usr/bin/env bash
set -euo pipefail

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
id=io.github.example.Lexicon
service=$id.Runner
interface=org.kde.krunner1
path=/runner

call() {
    busctl --user --timeout=5s call "$service" "$path" "$interface" "$@"
}

if [[ ${1-} == --without-data ]]; then
    [[ $(call Match s 'define bat') == 'a(sssida{sv}) 0' ]]
    [[ ! -e $LEXICON_SMOKE_MARKER ]]
    exit 0
fi

if [[ ${1-} == --on-bus ]]; then
    busctl --user --activatable --no-legend list | awk -v name="$service" '$1 == name { found = 1 } END { exit !found }'
    if busctl --user --acquired --no-legend list | awk -v name="$service" '$1 == name { found = 1 } END { exit !found }'; then
        printf 'Runner was already active.\n' >&2
        exit 1
    fi
    reply=$(call Match s 'define BAT')
    printf '%s\n' "$reply"
    [[ $reply == 'a(sssida{sv}) 3 '* ]]
    [[ $reply == *'"category" s "Dictionary"'* ]]
    [[ $reply == *'"subtext" s "Fixture definition for a tool & its use."'* ]]
    [[ $reply == *'"multiline" b false'* ]]
    read -r _ _ match_id _ <<< "$reply"
    match_id=${match_id:1:-1}
    [[ $match_id =~ ^v1:[a-f0-9]+:[a-f0-9]+$ ]]
    [[ $(call Match s 'DICT Bat') == *"\"$match_id\""* ]]
    for query in 'unrelated query' 'define xyzzy' 'bat' 'definebat'; do
        [[ $(call Match s "$query") == 'a(sssida{sv}) 0' ]]
    done
    [[ $(call Match s 'define batf') == *'(suggestion)" "accessories-dictionary-symbolic" 30 '* ]]
    [[ $(call Actions) == 'a(sss) 0' ]]

    # Distinct calls overlap while retaining their own result and ranking.
    call Match s 'dict took off' > "$XDG_RUNTIME_DIR/inflected" &
    first=$!
    call Match s 'define café' > "$XDG_RUNTIME_DIR/accented" &
    second=$!
    wait "$first"
    wait "$second"
    [[ $(cat "$XDG_RUNTIME_DIR/inflected") == *'"accessories-dictionary-symbolic" 50 '* ]]
    [[ $(cat "$XDG_RUNTIME_DIR/accented") == *'"accessories-dictionary-symbolic" 70 '* ]]

    signature=$(busctl --user introspect "$service" "$path" "$interface")
    printf '%s\n' "$signature"
    awk '
        $1 == ".Actions"  && $2 == "method" && $3 == "-"  && $4 == "a(sss)" { actions = 1 }
        $1 == ".Match"    && $2 == "method" && $3 == "s"  && $4 == "a(sssida{sv})" { match_method = 1 }
        $1 == ".Run"      && $2 == "method" && $3 == "ss" && $4 == "-" { run = 1 }
        $1 == ".Teardown" && $2 == "method" && $3 == "-"  && $4 == "-" { teardown = 1 }
        END { exit !(actions && match_method && run && teardown) }
    ' <<< "$signature"

    call Teardown
    # The forged pair contains real IDs belonging to different entries.
    forged=v1:666978747572653a6261742d6e:666978747572653a6261742d762d31
    for candidate in forged-id "$forged"; do
        if call Run ss "$candidate" '' 2>/dev/null; then
            printf 'Runner accepted an invalid result ID.\n' >&2
            exit 1
        fi
    done
    if call Run ss "$match_id" forged-action 2>/dev/null; then
        printf 'Runner accepted an invalid action.\n' >&2
        exit 1
    fi
    [[ ! -e $LEXICON_SMOKE_MARKER ]]
    call Run ss "$match_id" ''
    for ((attempt = 0; attempt < 50; attempt++)); do
        [[ ! -s $LEXICON_SMOKE_MARKER ]] || break
        sleep 0.02
    done
    expected=$(printf '%s\n' "$XDG_DATA_HOME/lexicon/dictionary.sqlite" --entry-id fixture:bat-n --sense-id fixture:bat-n-1)
    [[ $(cat "$LEXICON_SMOKE_MARKER") == "$expected" ]]
    if [[ -n ${LEXICON_QMLTESTRUNNER:-} ]]; then
        QT_QPA_PLATFORM=offscreen "$LEXICON_QMLTESTRUNNER" -input "$root/tests/tst_krunner.qml"
    fi
    exit 0
fi

tmp=$(mktemp -d /tmp/lexicon-smoke.XXXXXXXX)
trap 'rm -rf -- "$tmp"' EXIT
export XDG_DATA_HOME=$tmp/prefix/share XDG_DATA_DIRS=$tmp/empty XDG_RUNTIME_DIR=$tmp/runtime
export LEXICON_SMOKE_MARKER=$tmp/launched
unset LEXICON_DATABASE

mkdir -- "$tmp/bin" "$XDG_RUNTIME_DIR" "$XDG_DATA_DIRS"
chmod 700 "$XDG_RUNTIME_DIR"
bin_dir=${LEXICON_BIN_DIR:-"$root/target/debug"}
for binary in lexicon-runner lexicon-import; do
    ln -s -- "$bin_dir/$binary" "$tmp/bin/$binary"
done
(
    cd -- "$root"
    LEXICON_TEST_FIXTURE_OUTPUT=$tmp/fixture.sqlite cargo test --locked -p lexicon-import tests::write_runner_fixture -- --ignored --exact
)
cat > "$tmp/bin/lexicon-app" <<'STUB'
#!/usr/bin/env bash
printf '%s\n' "$LEXICON_DATABASE" "$@" > "$LEXICON_SMOKE_MARKER"
STUB
chmod +x "$tmp/bin/lexicon-app"
LEXICON_BIN_DIR=$tmp/bin LEXICON_DATABASE_FILE=$tmp/fixture.sqlite "$root/scripts/install-local.sh" "$tmp/prefix"
LEXICON_DATABASE=$tmp/missing.sqlite dbus-run-session -- "$root/scripts/smoke-runner.sh" --without-data
dbus-run-session -- "$root/scripts/smoke-runner.sh" --on-bus
printf 'preserve me\n' > "$XDG_DATA_HOME/lexicon/user.sqlite"
"$root/scripts/uninstall-local.sh" "$tmp/prefix"
[[ $(cat "$XDG_DATA_HOME/lexicon/user.sqlite") == 'preserve me' ]]
[[ ! -e $tmp/prefix/bin/lexicon && ! -e $tmp/prefix/bin/lexicon-runner ]]
[[ ! -e $XDG_DATA_HOME/dbus-1/services/$service.service ]]
[[ ! -e $XDG_DATA_HOME/krunner/dbusplugins/$service.desktop ]]
[[ ! -e $XDG_DATA_HOME/applications/$id.desktop ]]
[[ ! -e $XDG_DATA_HOME/lexicon/dictionary.sqlite && ! -e $XDG_DATA_HOME/lexicon/licenses/WNDB_License.txt ]]
printf 'Private-bus smoke test passed.\n'
