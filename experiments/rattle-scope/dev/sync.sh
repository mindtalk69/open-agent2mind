#!/bin/bash
# Lets antt alone check the statement (without the system calls) and the lemmas, which is quicker than the Rattle build.
cd "$(dirname "$0")"; R=/home/user/ext/rattle
mkdir -p src/Specs src
python3 -I - <<'P'
s=open('../specs/Lib.antt').read()
i=s.index('-- It only reads its input.')
s=s[:i]
s='\n'.join(l for l in s.split('\n') if not l.startswith(('pub from Rattle','from Rattle')))
open('src/Specs.antt','w').write(s)
P
fix(){ sed 's/Rattle\.scope_check\.crate\.proofs/dev/; s/Rattle\.scope_check\.specs/dev.Specs/; s/^from RattleGenerated.Prelude use ThisTarget.*//; s/^mod .*ThisTarget⦄ where//' "$1"; }
fix ../specs/Steps.antt > src/Specs/Steps.antt
[ ! -f ../proofs/Names.antt ] || fix ../proofs/Names.antt > src/Names.antt
echo 'pub mod Specs' > src/Lib.antt; [ -f src/Names.antt ] && echo 'pub mod Names' >> src/Lib.antt
echo "{\"name\":\"dev\",\"mounts\":{\"std\":\"$R/antt/lib\",\"native\":\"$R/antt/lib/native\"},\"native-extensions\":[\"nat\"]}" > antt-project.json
[ ! -f ../proofs/Meaning.antt ] || { fix ../proofs/Meaning.antt > src/Meaning.antt; echo 'pub mod Meaning' >> src/Lib.antt; }
