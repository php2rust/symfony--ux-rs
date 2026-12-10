#!/usr/bin/env bash
# Record vectors from real PHP (the oracle) for the Rust tests.
#
#   scripts/record.sh stimulus-bundle  crates/stimulus-bundle/tests/data/stimulus_bundle.json
#   scripts/record.sh twig-component-lexer  crates/ux-twig-component/tests/data/component_lexer.json
#   scripts/record.sh ux-icons-kernel  crates/ux-icons/tests/data/kernel.json
#   scripts/record.sh template-icon-finder  crates/ux-icons/tests/data/template_icon_finder.json
#   scripts/record.sh ux-icons-commands  crates/ux-icons/tests/data/commands.json
#   scripts/record.sh live-component-hydrator  crates/ux-live-component/tests/data/live_component_hydrator.json
#   scripts/record.sh live-component-subscriber  crates/ux-live-component/tests/data/live_component_subscriber.json
#   scripts/record.sh all
#
# Each target runs oracle/recorders/<recorder>.php in the oracle (Docker)
# and writes its JSON under the crate's tests/data/. The kernel recorders
# also need the Composer install of oracle/kernel/composer.json, made in
# upstream/kernel-vendor/ with the composer:2 image on first use (set
# CA_BUNDLE to a CA file for a proxy). Without Docker, set
# ORACLE=local to run the recorders with the PHP on the PATH (the file
# records the PHP version it was made with).
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
export MSYS_NO_PATHCONV=1
[[ -d upstream ]] || { echo "Fetch upstream first (scripts/fetch-upstream.sh)" >&2; exit 1; }

if [[ "${ORACLE:-docker}" == local ]]; then
    oracle() { ORACLE_WORK=$root php -d display_errors=stderr "$@"; }
else
    # The build log does not go into a recorder's JSON output.
    docker compose -f oracle/compose.yaml build php >&2
    oracle() { docker compose -f oracle/compose.yaml run --rm -T php "$@"; }
fi

# record OUT RECORDER: run RECORDER, check that it wrote JSON, move it to OUT.
record() {
    local out=$1 tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle "oracle/recorders/$2" > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1], encoding="utf-8"))), "entries")' "$tmp"
    mv "$tmp" "$out"
    echo "written to $out"
}

# The kernel recorders' Composer install (upstream/kernel-vendor).
kernel_install() {
    local dir=upstream/kernel-vendor
    [[ -f $dir/vendor/autoload.php ]] && return 0
    mkdir -p "$dir"
    cp oracle/kernel/composer.json "$dir/composer.json"
    local ca=()
    [[ -f ${CA_BUNDLE:-} ]] && ca=(-v "$CA_BUNDLE:/ca.crt:ro" -e SSL_CERT_FILE=/ca.crt -e COMPOSER_CAFILE=/ca.crt)
    ${DOCKER:-docker} run --rm -v "$root/$dir:/app" "${ca[@]}" -e HTTPS_PROXY -e https_proxy \
        -w /app composer:2 install --no-interaction --ignore-platform-reqs >&2
}

stimulus_bundle() { record crates/stimulus-bundle/tests/data/stimulus_bundle.json stimulus_bundle.php; }
twig_component_lexer() { record crates/ux-twig-component/tests/data/component_lexer.json twig_component_lexer.php; }
ux_icons_kernel() { kernel_install; record crates/ux-icons/tests/data/kernel.json ux_icons_kernel.php; }
ux_icons_commands() { kernel_install; record crates/ux-icons/tests/data/commands.json ux_icons_commands.php; }
live_component_hydrator() { kernel_install; record crates/ux-live-component/tests/data/live_component_hydrator.json live_component_hydrator.php; }
live_component_subscriber() { kernel_install; record crates/ux-live-component/tests/data/live_component_subscriber.json live_component_subscriber.php; }
template_icon_finder() { kernel_install; record crates/ux-icons/tests/data/template_icon_finder.json template_icon_finder.php; }

case "${1:-}" in
    stimulus-bundle) stimulus_bundle ;;
    twig-component-lexer) twig_component_lexer ;;
    ux-icons-kernel) ux_icons_kernel ;;
    template-icon-finder) template_icon_finder ;;
    ux-icons-commands) ux_icons_commands ;;
    live-component-hydrator) live_component_hydrator ;;
    live-component-subscriber) live_component_subscriber ;;
    all) stimulus_bundle; twig_component_lexer; ux_icons_kernel; template_icon_finder; ux_icons_commands; live_component_hydrator; live_component_subscriber ;;
    *) echo "usage: scripts/record.sh stimulus-bundle|twig-component-lexer|ux-icons-kernel|template-icon-finder|ux-icons-commands|live-component-hydrator|live-component-subscriber|all" >&2; exit 2 ;;
esac
