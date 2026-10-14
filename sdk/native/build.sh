#!/usr/bin/env bash
set -euo pipefail
family=$1
adapter=$2
environment=$3
cd "$adapter"
mkdir -p "$environment/build"
if ! pkg-config --exists json-c; then
 printf '%s\n' 'Runinator native SDK requires json-c development files and pkg-config.' >&2
 exit 1
fi
read -r -a json_flags <<< "$(pkg-config --cflags json-c)"
read -r -a json_libs <<< "$(pkg-config --libs json-c)"
gcc -std=c17 -O2 -fPIC -Wall -Wextra "${json_flags[@]}" -c .runinator-sdk/native/runinator.c -o "$environment/build/runinator-native.o"
exe_suffix=''
case "$(uname -s)" in MINGW*|MSYS*|CYGWIN*) exe_suffix='.exe';; esac
output="$environment/runinator-package$exe_suffix"
case "$family" in
 c|cpp)
  files=()
  if [[ "$family" == c ]]; then compiler=gcc; standard=c17; extension=c; else compiler=g++; standard=c++20; extension=cpp; fi
  while IFS= read -r file; do files+=("$file"); done < <(find . -path './.runinator-sdk' -prune -o -name "*.$extension" -type f -print | sort)
  "$compiler" "-std=$standard" -O2 -Wall -Wextra "${json_flags[@]}" "${files[@]}" "$environment/build/runinator-native.o" "${json_libs[@]}" -o "$output"
  ;;
 fortran)
  mkdir -p "$environment/fortran"
  gfortran -std=f2018 -J"$environment/fortran" -c .runinator-sdk/fortran/runinator.f90 -o "$environment/build/runinator-fortran.o"
  files=()
  while IFS= read -r file; do files+=("$file"); done < <(find . -path './.runinator-sdk' -prune -o -name '*.f90' -type f -print | sort)
  gfortran -std=f2018 -J"$environment/fortran" -I"$environment/fortran" "${files[@]}" "$environment/build/runinator-fortran.o" "$environment/build/runinator-native.o" "${json_libs[@]}" -o "$output"
  ;;
 ada)
  mkdir -p "$environment/ada"
  gnatmake -q -gnat2022 -I.runinator-sdk/ada -D "$environment/ada" main.adb -o "$output" -largs "$environment/build/runinator-native.o" "${json_libs[@]}"
  ;;
 cobol)
  read -r -a cob_flags <<< "$(pkg-config --cflags libcob 2>/dev/null || true)"
  cobc -c -A "${json_flags[*]}" .runinator-sdk/cobol/bridge.c -o "$environment/build/cobol-bridge.o"
  files=(main.cob)
  while IFS= read -r file; do files+=("$file"); done < <(find . -path './.runinator-sdk' -prune -o -name '*.cob' ! -name main.cob ! -name 'runinator-api.*' -type f -print | sort)
  args=();for flag in "${json_libs[@]}"; do args+=("$flag"); done
  cobc -x -free -Wall -I.runinator-sdk/cobol "${files[@]}" .runinator-sdk/cobol/runinator.cob "$environment/build/runinator-native.o" "$environment/build/cobol-bridge.o" "${args[@]}" -o "$output"
  ;;
 haskell)
  ghc -O2 -Wall -outputdir "$environment/build" -i.runinator-sdk/haskell -i. Main.hs "$environment/build/runinator-native.o" "${json_libs[@]}" -o "$output"
  ;;
 ocaml)
  gcc -O2 -I"$(ocamlc -where)" "${json_flags[@]}" -c .runinator-sdk/ocaml/runinator_stubs.c -o "$environment/build/ocaml-stubs.o"
  files=()
  while IFS= read -r file; do files+=("$file"); done < <(find . -path './.runinator-sdk' -prune -o -name '*.ml' -type f -print | sort)
  read -r -a sorted <<< "$(ocamlfind ocamldep -sort .runinator-sdk/ocaml/runinator.ml "${files[@]}")"
  args=();for flag in "${json_libs[@]}"; do args+=(-cclib "$flag"); done
  ocamlfind ocamlopt -package yojson -linkpkg -I .runinator-sdk/ocaml "${sorted[@]}" "$environment/build/runinator-native.o" "$environment/build/ocaml-stubs.o" "${args[@]}" -o "$output"
  ;;
 commonlisp)
  shared='-shared';[[ "$(uname -s)" != Darwin ]] || shared='-dynamiclib'
  gcc "$shared" "$environment/build/runinator-native.o" "${json_libs[@]}" -o "$environment/libruninator-sdk.so"
  sbcl --noinform --disable-debugger --load .runinator-sdk/commonlisp/runinator.lisp --quit
  ;;
 *) printf 'Unsupported native SDK family: %s\n' "$family" >&2; exit 1;;
esac
