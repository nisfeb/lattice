::  mar/lattice/page-edit: a receiver's atomic save of a shared page,
::  poked at the owner's /page-edit.sig (+page-edit in
::  /lib/lattice-share-types). The sender comes from the poke's transport,
::  never from this payload.
::
/<  ls  /lib/lattice-share-types.hoon
|_  act=page-edit:ls
++  grad  %noun
++  grow
  |%
  ++  noun  act
  --
++  grab
  |%
  ++  noun  page-edit:ls
  --
--
