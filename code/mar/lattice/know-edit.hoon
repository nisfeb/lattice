::  mar/lattice/know-edit: a receiver's save of a shared memory, poked at
::  the owner's /know.sig (+know-edit in /lib/lattice-share-types). The
::  sender comes from the poke's transport, never from this payload.
::
/<  ls  /lib/lattice-share-types.hoon
|_  act=know-edit:ls
++  grad  %noun
++  grow
  |%
  ++  noun  act
  --
++  grab
  |%
  ++  noun  know-edit:ls
  --
--
