::  /lib/lattice-templates, the page-tree templates the app ships. Each is a
::  list of [rel-path kind raw-body]. The nexus lays them down under
::  /template/<name>/ on writer start (if absent) and instantiates a copy under
::  /page/<your-name>/ on demand, rewriting the leading /<name> path to yours.
::
::  Templates reference their own root by the template NAME (e.g. /site), so a
::  page's own-tree deps/links rewrite cleanly when instantiated elsewhere.
::  Kept small on purpose. Instantiation is one writer round-trip per page.
::
|%
::  +site: a themed static site. An auto-index home lists the content pages.
::  A css theme styles every page (nearest-theme convention). Publish the whole
::  folder to the clear web with one action.
::
++  site
  ^-  (list [rel=path kind=@tas body=@t])
  :~  [/index %index '']
      :-  /welcome
      :-  %md
      '''
      # Welcome

      This is your new site, made from a template.

      Edit this page, add more markdown pages in this folder, and edit
      `theme.css` to restyle everything. When you are ready to go live, select
      this folder in **Files** and choose **clearweb** (public web) or
      **shared** (Urbit) in the **Page** panel to publish the whole site in one
      action.
      '''
      :-  /about
      :-  %md
      '''
      # About

      A page about you or your project. Just markdown — the site turns it into a
      themed page automatically when you publish.
      '''
      :-  /theme
      :-  %css
      '''
      body{font-family:system-ui,-apple-system,sans-serif;color:#1a1a1a;background:#fafafa;margin:0}
      .site,.page{max-width:46rem;margin:0 auto;padding:2rem 1.5rem}
      .site header h1{margin:0;font-size:2rem;border-bottom:2px solid #1a6ed8;padding-bottom:.6rem}
      .site .nav{list-style:none;padding:0;display:grid;grid-template-columns:repeat(auto-fill,minmax(12rem,1fr));gap:1rem;margin-top:1.5rem}
      .site .nav a{display:block;padding:1rem;border:1px solid #ddd;border-radius:12px;text-decoration:none;color:#1a6ed8;background:#fff;text-transform:capitalize}
      .site .nav a:hover{border-color:#1a6ed8;box-shadow:0 4px 16px #1a6ed81f}
      .page h1,.page h2{border-bottom:1px solid #eee;padding-bottom:.2rem}
      .page a,.page .home a{color:#1a6ed8}
      @media(prefers-color-scheme:dark){body{color:#e6e6e6;background:#161616}.site .nav a{background:#242424;border-color:#444}.page h1,.page h2{border-color:#333}}
      '''
  ==
::  +where: a page that shares your live location for a bounded time. The
::  logic lives in +live-location:lattice-pg, so this template is one call and
::  a fix reaches every page ever made from it.
::
::  It needs NO sharing switches to work. It is a private page until you
::  publish it, and that asymmetry is deliberate. Turning location sharing on
::  should be a thing you do, never a default you inherit.
::
::  Update it from your phone with anything that can POST with your session
::  cookie (iOS Shortcuts, Tasker, curl):
::    POST /apps/lattice/page-cmd?name=<your-page>   body: cmd=<lat>,<lon>,<acc>,<minutes>
::    POST /apps/lattice/page-cmd?name=<your-page>   body: cmd=stop
::
++  where
  ^-  (list [rel=path kind=@tas body=@t])
  :~  :-  ~
      :-  %hoon
      '''
      |=  [cmd=(unit @t) dat=(unit *) now=@da deps=(list [path *])]
      ^-  result
      (live-location cmd dat now /where "Where I am")
      '''
  ==
::  +guestbook: a public page anyone can sign. The logic lives in
::  +guestbook:lattice-pg (like +folder-index), so this template is a single
::  call and a fix to the builder reaches every guestbook ever created. The
::  path below is the template NAME, which instantiation rewrites to wherever
::  you create it, so the form always posts back to its own page.
::
::  Two owner actions turn it on (never implicit). This is the only public
::  write surface:
::    POST /page-share?name=<your-page>&mode=clearweb
::    POST /page-forms?name=<your-page>&on=1&cap=200&gap=10
::
++  guestbook
  ^-  (list [rel=path kind=@tas body=@t])
  :~  :-  ~
      :-  %hoon
      '''
      |=  [cmd=(unit @t) dat=(unit *) now=@da deps=(list [path *])]
      ^-  result
      (guestbook cmd dat /guestbook "Guestbook")
      '''
  ==
::  +shipped: every template the app lays down on writer start, by name. Adding
::  one here is all it takes. The laydown walks this list.
::
++  shipped
  ^-  (list [name=@tas pages=(list [rel=path kind=@tas body=@t])])
  :~  [%site site]
      [%guestbook guestbook]
      [%where where]
  ==
--
