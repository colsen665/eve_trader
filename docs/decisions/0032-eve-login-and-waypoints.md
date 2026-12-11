# 32. EVE login and waypoints

- Status: Accepted
- Date: 2026-12-08, updated 2026-12-10 (P13-5, P13-6)
- Chosen by: user on 2026-12-08 for setting routes in the game through an EVE login and ESI
  waypoints, a deal's from and to as one entry, and the favorites as a list of waypoints; user on
  2026-12-09 for the client ID and port in a file in the configuration directory, the callback on
  both loopback addresses, and `--login` and `--logout` used alone; user on 2026-12-10 for `g` as
  the waypoint key, and for several characters logged in, `--list`, `--logout N`, `--logout all`
  and what `--logout N` says of a damaged file, a status that cannot be read not dimmed, the
  character dialog with its two route lengths, its online status and its keys, the location and
  online scopes in the registration, the status of each waypoint answer in the log, and no login,
  waypoints or character dialog in the WASM build, published or served by the user; orchestrator
  for keeping a character's location and status out of the on-disk cache; plan for the rest

## Context
ADR 0009 left the EVE login out as needing a registered application and token storage. Setting the
autopilot needs it: recalled from ESI's documentation, `POST /ui/autopilot/waypoint/` takes a
destination (system, station or structure), whether to clear the other waypoints, and whether to
add at the start, and needs the scope `esi-ui.write_waypoint.v1`; that the route takes the scope
and a station as `destination_id` was checked in game by the user on 2026-12-10 (P13-4, below).
EVE's SSO is OAuth 2.0; for a program that cannot keep a secret it offers the authorization code
flow with PKCE, and the callback URL is fixed when the application is registered (recalled;
checked on 2026-12-10 for the callback and for PKCE with no secret, see Consequences).

## Decision
- The program logs in to EVE's SSO with PKCE. P13-1 asked for the waypoint scope only; since P13-5
  it asks for that and the two location scopes (below), and since P19-2 also for
  `esi-assets.read_assets.v1`, and keeps with each login the scopes its token names (ADR 0037). In
  the terminal, the browser is sent to the login page and the callback is answered on a loopback
  port fixed by the registration (plan). The application is registered by the user. Its client ID
  is kept in a local file, not in the repository (chosen by the user on 2026-12-08): `sso.json` in
  the program's configuration directory (chosen by the user on 2026-12-09, below), so a build from
  the published code needs an application of its own.
- The refresh token is kept in the data directory, readable by the user alone, and a key or option
  logs out and deletes it (plan). The access token is held in memory only.
- A key in the list sets the selected deal as one entry: its source station, clearing the other
  waypoints, then its destination station. Chosen by the user.
- A key in the favorites list (ADR 0031, which replaced the window) sets every favorite as
  waypoints, in the favorites' order, source then destination of each, with a station that repeats
  the one before it left out. Chosen by the user for the list from the favorites; plan for the
  order.
- Only the terminal logs in. Chosen by the user on 2026-12-10: the WASM build (the browser
  version of ADR 0027, published as the demo or served by the user) does not log in to EVE, so it
  has no waypoints and no character dialog. This replaces the earlier choice of the same day, which
  kept them for a WASM build the user serves (P13-3, dropped). A login in the published demo would
  also have built the client ID of the user's registration and its callback into a public web
  page, offered to anyone under the terms of EVE's developer license agreement, which the user
  signs for that registration.

### The login in the terminal (P13-1)

Decided for P13-1 by the user on 2026-12-09: the client ID and the callback's port are read at run
time from a file in the configuration directory, not compiled in and not tracked; the refresh token
is created readable by the user alone and deleted by `--logout`; the character's name is shown only
with its control characters taken out; the callback stays `http://localhost:PORT/callback`, and
the listener binds both `127.0.0.1:PORT` and `[::1]:PORT` (after the security review of P13-1).
The rest is plan, made by the task and its review:

- The file is `sso.json` in the configuration directory, `{"client_id": "...", "port": 8642}`. The
  client ID is letters, digits, `-` and `_`, at most 128; the port 1 to 65535. Without the file, or
  with a value that cannot be used, `--login` names the file's full path, says how to register the
  application and what to write, exits with status 1, and writes nothing.
- The listener binds the two addresses `localhost` can be taken to, so that a browser reaches it
  whichever it tries. A host without IPv6 (the bind of `::1` fails for want of the address or of
  the address family) listens on `127.0.0.1` alone; either address taken by another program ends
  the login with a message.
- Only a request for `/callback`, with a `Host` of `localhost`, `127.0.0.1` or `[::1]` at the port,
  and the login's `state` (compared in constant time) counts. The plan's "answers one request, and
  ends" is replaced: any other request, or one whose head has not arrived in 10 s, is answered 400
  with nothing saved, and the login keeps listening until its 5 minutes are up, for at most 32
  connections, then ends with a message. Connections are read concurrently, so a silent one holds
  up no other. Nothing a request carries is shown before its `state` matches. The callback ends the
  login: with an `error`, or without a code, it is refused and nothing is saved; otherwise its code
  is exchanged, the browser is answered in plain text (`nosniff`), and the listeners close.
- `--login` prints the login page's address and opens no browser: where no graphical browser is
  set, `xdg-open` can fall back to a text browser, which could reach EVE's SSO during a test run
  (inferred from its list of browsers, not tried); the address alone works wherever the browser
  is.
- PKCE: a verifier of 32 random bytes from the operating system, in base64url (43 characters); the
  challenge is `S256`. `state` is 16 random bytes. The address carries `response_type=code`, the
  callback, the client ID, the scope, the challenge and its method, and `state`. The exchange of
  the code sends `grant_type`, `code`, `client_id`, `code_verifier`, and `redirect_uri`.
- The token requests follow no redirect and go over HTTPS only, natively, so a code, verifier or
  refresh token reaches the token endpoint alone; a 3xx is an error. (In the browser fetch follows
  a 307 or 308 with the body and reqwest has no setting against it; the WASM build does not log
  in, so this does not arise.) An answer over 64 KiB is refused, and the text of the SSO in an
  error is made printable and cut.
- The refresh token is kept in `login.json` in the data directory, `{"refresh_token": "...",
  "character": {"id": ..., "name": "..."}}`, by the private variant of the program's file store:
  a temporary file created new with mode 0600 on Unix (never an existing file or a link), renamed
  over the old one. On Windows the file has the data directory's permissions; not tried. A refresh
  that hands out a new refresh token writes it the same way; where that write fails, the session
  keeps the new tokens and says so. A damaged `login.json` is said by the kind of fault and its
  line and column, never its text. `--logout` deletes the file and the temporary files a stopped
  write left, says so or says there was no login, and does not revoke the login at EVE. Since
  P13-5 the file holds a list and `--logout` takes a character's number (below).
- The access token is held in memory by a `Session`, which refreshes it when it is within a minute
  of its expiry, from `expires_in` or else the token's `exp`, a lifetime taken as at least 60 s and
  at most 24 h. A refusal (a 4xx) of a refresh or of a code is an error that says to log in again;
  a server error or no connection is not. Correction, P13-6: taking every 4xx for a refusal asked
  for a needless new login (seen on 2026-12-10); since then only OAuth's `invalid_grant` and
  `invalid_token` are a refusal (*Which refusals ask for a new login*, below).
- The character comes from the access token's claims, `sub` as `CHARACTER:EVE:<id>` and `name`, and
  the name goes through the program's `printable`, which replaces control characters and those that
  reorder text, and is cut to 64 characters. The token's signature is not checked against EVE's
  keys: the token comes straight from the token endpoint over TLS, in answer to the program's own
  request (OpenID Connect lets TLS stand in for the signature of an ID token so received, recalled;
  the same reasoning is applied here), the character is only shown, and ESI checks the token on
  each use. Checking would need EVE's key set, fetched and kept, and an RSA library.
- `src/sso.rs` builds for the page too, except the files and the listener; `sha2` and `base64`,
  already in the dependency tree, are now direct dependencies.
- Not done, as recorded: a warning when an existing `login.json` has a wider mode (it is replaced
  by a file of mode 0600 at the next write), and a revocation at EVE on `--logout`.

### The waypoints in the terminal (P13-2)

Chosen by the user on 2026-12-10: the key is `g`, in the list of deals and in the favorites list.
The rest is plan.

- The request is `POST {ESI base}/ui/autopilot/waypoint/` (the base the client uses for every
  route, with no version in the path) with `add_to_beginning`, `clear_other_waypoints`, and
  `destination_id` in the query, no body, and the access token as `Authorization: Bearer`, marked
  sensitive. ESI is recalled to answer 204 with no body (a 2xx was observed on 2026-12-10, whether
  exactly 204 was not seen); any 2xx counts as set. It goes through the client's own `send`, so it
  is spaced by the rate-limit group of its route (`POST ui/autopilot/waypoint`).
- Chosen by the user on 2026-12-10: a waypoint request is not sent again when its answer may have
  been lost, since it may have been acted on, and a resend would add the station twice. A timeout,
  a dropped connection, a body cut off, or a 5xx is the request's answer: the rest is stopped and
  the view says the last station may or may not be set. A request ESI refused before acting, a 420
  or a 429, is sent again after the client's usual hold. This is the request's own setting in the
  client (`Sending::resend_lost`), so other requests keep their retries.
- In the list, `g` sends the selected deal's source with `clear_other_waypoints=true`, then its
  destination with `false`, both with `add_to_beginning=false`. In the favorites, `g` sends the
  source and destination of each favorite in the favorites' order, whatever the row selected, the
  first with `true` and the rest with `false`; a station that repeats the one directly before it,
  within a favorite or across two, is left out. The `destination_id` is the deal's or the
  favorite's location ID (a station was accepted, checked in game on 2026-12-10; a system and a
  structure are recalled).
- The requests go one at a time, on a task beside the jobs, which asks nothing of the data in
  memory, so `g` works while a re-check, `i`, or a fetch for a favorite runs. A second `g` while
  waypoints are being set is refused. `Esc` stops the task: requests answered stay set, the one in
  flight is dropped.
- A request that ESI refuses (a 4xx) or that fails stops the rest. The view says how many were set
  before it, ESI's status or the failure, and the station, and for a failure that may have been
  acted on, that the station may or may not be set; the log has the cut and printable text of the
  error. Only the status is on the line, not ESI's own text. Text from ESI and the SSO that reaches
  the log or the screen goes through `printable`, and is cut.
- The login is opened when `g` is first pressed, from `login.json` and `sso.json`, and kept for the
  run, so one refresh serves the requests while the access token lasts. Without `login.json` or
  `sso.json`, `g` says "Not logged in to EVE. Run eve_trader --login, then press g again" and does
  nothing else; where `login.json` cannot be read, or EVE refuses the refresh (`needs_login`), it
  asks to log in again with `--login`, and no waypoint request is sent. A refresh that cannot reach
  the SSO or gets an answer it does not understand is said with the start of its text and a
  pointer to the log, and does not ask for a new login (chosen by the user on 2026-12-10: only a
  refusal does). The view never logs in. Since P13-5, `g` reads the files each time it opens the
  character dialog (below).
- In the WASM build `g` is not in the help or footer, and the key does nothing.
- The footers of the list and of the favorites gain `g go` and stay within 80 columns, as before:
  `f filter` for `f filters` in the list's, and `Enter list` and `d/m del` for `Enter in list` and
  `d/m remove` in the favorites' (the shorter labels accepted by the user on 2026-12-10).
- Checked in game by the user on 2026-12-10: in the terminal view, `g` set the waypoints in game
  for a deal and for the favorites list, with one "Waypoint set: <station>" line in the log per
  station, and also for a route starting at the station the character was in. So `POST
  /ui/autopilot/waypoint/` with the scope `esi-ui.write_waypoint.v1`, a station as
  `destination_id`, and a success answer (2xx) are observed. Inferred, not observed: the view keeps
  no access token from `--login`, so the first `g` got its access token by a refresh, which
  therefore succeeded against EVE.
- Unverified: whether the answer is exactly 204 with no body, the route's other parameters as
  recalled, a system or a structure as `destination_id`, the route's rate-limit group and cost,
  that the order of the requests as above gives the route in the game client in that order (the
  waypoints were seen set, their order was not reported). Tested against a local stand-in for ESI
  and one for the SSO, and by the check above.
- Seen by the user on 2026-12-10: with the character not in game, ESI answers the request with
  success and the waypoint is not set in game, so the view says it was set. Accepted by the user
  for this iteration; the character dialog (P13-5) shows which characters are in game.
- Seen by the user on 2026-12-11 in the `w` log: `G` for a character not in game and `g` for one
  in game each logged two `Waypoint set: … (204)` lines, so ESI answers both with 204 and the
  status does not tell them apart.

### Which refusals ask for a new login (P13-6)
- Seen on 2026-12-10: a 4xx answer to a refresh with a saved token that worked again in the next
  view (every 4xx was taken for a refused login). Which answer EVE gave is not known. Chosen by
  the user on 2026-12-10: only `invalid_grant` and `invalid_token` ask for `--login`, after one
  retry after a short pause; `invalid_client` and `unauthorized_client` name `sso.json`; any other
  4xx, among them 429, 408, a 403 without an OAuth answer and `temporarily_unavailable`, says that
  EVE's login did not answer now, with the status and `Retry-After`, and asks for no new login.

Built by the task, as plan where not said above, with the fix round after its review (chosen by
the user on 2026-12-10 where said):

- The token endpoint's client errors are sorted by the `error` of an OAuth answer (JSON), the
  status alone deciding nothing: `invalid_grant` and `invalid_token` are `Refused` (asks for
  `--login`); `invalid_client` and `unauthorized_client` are `BadClient` (names the client ID in
  `sso.json`); `invalid_request` and `invalid_scope` are `RequestRefused`, a fault that lasts,
  which asks for no new login and is not tried again (chosen by the user in the fix round,
  correcting the first build, which took them as `NotNow`); every other client error, also one
  whose body is no OAuth answer, as a page of a server in front of the SSO, is `NotNow`, with its
  status and `Retry-After`. A server error, a 3xx and an answer that is not understood stay as
  before. The text of an error is made printable and cut as before; a page's text is never shown.
- `Retry-After` is read as a number of seconds or as an HTTP date; a date is taken against the
  answer's `Date`, as ESI's `Expires` is, so that a clock that is off does not move it. A wait of
  more than a day, as a date against a `Date` of 1970, is taken as no `Retry-After`, as is
  anything that cannot be read (correction from the review: the first build took any wait, and
  showed a time of day for a wait of a year). The expiry of the access token and the time of
  `Retry-After` count from when the answer came (correction from the review: the first build
  counted from before the wait for another caller's refresh and the pause).
- A refresh refused as `Refused` is sent once more, with the same refresh token, after 2 s, unless
  the answer was a 429 or had `Retry-After`; the answer to the second is the refresh's. Where that
  is another answer than a refusal, its text keeps the first refusal, for the log; a refusal that
  the second try turns into tokens says nothing, as the session has no log of its own. Only a
  refresh is sent again: the exchange of `--login`'s code is sent once, a code being good for one
  exchange. The pause runs within the refresh, holding the session's login as a refresh does, so
  the same character's other requests wait for it. It looks every 50 ms whether the program
  quits; once it does, the pause ends, the first refusal is the answer, and no second request
  starts. A second request that started just before the program quit is not stopped: it ends
  within the token request's 30 s, inside the 31 s of the wait at the end (correction from the
  review: the first build said nothing was sent after the wait began, which the code does not
  guarantee). Nothing is saved after a refusal, so ending it loses nothing.
- A refusal that is final, after the second try or where none is made, is remembered with its
  refresh token, and the session's later requests get it without asking EVE until the token
  changes (from the review: the first build sent the refused token twice for each request, as did
  each request that waited behind it).
- The view: the status line of `g` says "EVE's login did not answer now (HTTP 429). g tries again
  after HH:MM:SS", without the time where there was no `Retry-After`; the dialog's reason under the
  character says "EVE's login did not answer now (429), g again from HH:MM:SS" ("from", since
  "after" with a date runs past the dialog's 66 columns), or "..., g tries again". The time is the
  machine's, in its time zone, as the dialog's other times, with the day and month before it, as
  "11 Dec 01:00:00", where it is not today. A refused application says "EVE's login refused the
  client ID in sso.json. w has the log" on the status line and "sso.json's client ID was refused, w
  has the log" in the dialog. A refused request says "EVE's login refused the request (code), w
  has the log" in both; for `invalid_scope` the log's text adds that `--login` with the character
  logs it in with the needed permissions, which does not fit the dialog's width. The log has each
  error with EVE's text.
- Unverified: which answer EVE gave on 2026-12-10; whether EVE's login sends `Retry-After`, and
  in which form; which OAuth codes it answers which fault with. Tested against a local stand-in
  for the SSO only.

### Several characters and the character dialog (P13-5)

Chosen by the user on 2026-12-10, before the task:

- Several characters can be logged in at once. `--login` logs in one more character and keeps the
  others. `--list` prints each saved character with a number and its name. `--logout N` logs out
  the character with number `N` in that list, and only it.
- `g` opens a character dialog that lists each logged-in character with its jumps from its current
  system to the first waypoint (the deal's source, or the first favorite's source), by two routes
  only: the shortest, and through systems of security 0.5 and above (`0.5..`, as `--security`
  writes it). The waypoints go to the character chosen there.
- After seeing that ESI accepts a waypoint for a character not in game and sets nothing: the dialog
  asks ESI whether each character is in game and shows it, which needs the scope
  `esi-location.read_online.v1` (recalled). The application is registered with it and with
  `esi-location.read_location.v1` besides `esi-ui.write_waypoint.v1`; `--login` asks for the three,
  and a character logged in before logs in again to grant them.
- The dialog's keys: Up and Down select a character; a character not in game is dimmed; `g` (or
  Enter) on a character in game sets the route and closes the dialog; `g` (or Enter) on a dimmed
  character asks ESI again whether it is in game, and an answer still within ESI's cache (about
  60 s, recalled) says so with the time ESI updates it; `G` sets the route for the selected
  character whether or not ESI says it is in game, for when ESI's online status lags; Esc closes
  the dialog and sends nothing.
- Accepted: a character that leaves the game between the check and `g` gets a route that the game
  does not set, since ESI's answer did not tell the two apart when it was seen (a success both
  ways). The view logs the HTTP status of each waypoint answer, `Waypoint set: <station> (204)`, so
  that a later live test can compare the answers for a character in game and one not in game.
  Compared by the user on 2026-12-11 (P13-4, above): 204 both ways, so the dialog's dimming stays
  the only sign.
- The texts speak of characters; the program has no notion of the game's accounts (the user's
  preference).

Chosen by the orchestrator, as plan: the answers about a character, its location and whether it is
in game, are kept in memory only and never written to the on-disk ESI cache.

The rest is plan, made by the task:

- `login.json` keeps the list, `{"characters": [{"refresh_token": "...", "character": {"id": ...,
  "name": "..."}}, ...]}`, in the order of login, written as before by the private file store (mode
  0600, a new temporary file renamed over the old). P13-1's single login, `{"refresh_token": "...",
  "character": ...}`, is read as a list of one, character 1, and is written in the list's form at
  the next change. An empty object is no login. The file name stays, so the paths of P13-1 and the
  README hold.
- A character's number is its position in that order, from 1, and changes when one before it is
  logged out. A login replaces the entry of the same character (by its ID), which keeps its number,
  or else is added at the end. A login whose token named no character is its own entry, found by
  its refresh token.
- A refresh that hands out a new refresh token replaces the entry of the login it refreshed, the
  same character, or the same old refresh token; where that entry is gone, logged out by `--logout
  N` while the view ran, it is not added again. So `RefreshStore::save` takes the login it replaces
  as well; the store's `load` went, the list being read by `TokenFile::logins`.
- Correction, from the second review of P13-5: matching by the character let a session in use
  replace a login of its character made since, after a logout and a new `--login` (seen in a
  probe). Built instead: a refresh's new refresh token replaces only the entry whose refresh token
  is the one the session last saved, and nothing where none is. The session keeps that login as
  last saved apart from the token it uses, and changes it only after a save succeeds, so after a
  failed save the next refresh replaces the entry the file still has, and the dialog, which keeps a
  session only while the file holds its login, keeps it.
- On a damaged `login.json` (said as before) the next `--login` replaces it with the new
  character alone, since no other could use it; a refresh does not, and says the fault.
- Correction, from the review of P13-5: the plan said that two programs writing the file at once
  were not guarded against and that the later write wins. Within one view two characters' refreshes
  also overlapped, and shared one temporary file's name (the process ID), so saves were lost (a
  reviewer's forced test lost 3652 of 4000). Built instead: every change of `login.json` (a save of
  a login or of a new refresh token, `--logout N`, `--logout all`) reads, changes and writes it
  holding a lock: a mutex within the process, and the advisory lock of `login.lock` in the data
  directory across processes, so a running view and `--login` or `--logout` do not undo each other.
  Each write has a temporary file of its own, `login.<process ID>-<count>.tmp`, and a failed write
  removes only its own. `login.lock` is empty and stays.
- Chosen by the user on 2026-12-10, after the review: where `login.json` is damaged, `--logout N`
  names the file, says that `--logout all` deletes it, and changes nothing. `--logout all` deletes
  `login.json` and its temporary files whatever they hold, also an intact file, and says so. Every
  logout deletes the temporary files that stopped writes left, under the lock, since one may hold
  the token of the character logged out.
- From the second review: `--logout all` deletes `login.json` before the temporary files, and the
  sweep leaves a directory of a temporary file's name and deletes a link as a link; where a
  temporary file cannot be deleted, the error names it and says that the logout was done.
  `--list` on a damaged file names `--logout all` beside `--login`. `TokenFile`'s write and
  delete are private, so every change goes through the lock.
- Quitting the view waits for the refreshes in flight, at most the token request's timeout and a
  second (31 s), so that a new refresh token the SSO handed out is saved rather than dropped with
  the runtime; it says so on standard error only once it has waited half a second.
- From the third review (security check; "observed" where a probe showed it):
  - N1 (observed): a failed save was tried again only when a later refresh handed out a token
    other than the one held. Now each use of the session saves the held login where it is not the
    one last saved, without failing the request where it still cannot be, and the program tries
    once more as it quits, saying on standard error what still could not be saved.
  - N2 (observed, with a stretched window): quitting did not stop the dialog's checks or the
    waypoints being set, so a refresh could start after the wait looked and be dropped. Now the
    view's quit stops them, and once the wait began no refresh starts: the request fails instead,
    and its login is unchanged.
  - N3 (inferred): the view's Ctrl-C handler stayed installed, so Ctrl-C could not cut the wait.
    The wait now ends at Ctrl-C too, and its line says so.
  - N4 (inferred): a save waited for the lock file without bound, on a runtime thread, so a
    program holding `login.lock` kept eve_trader from exiting. A change now waits up to 10 s
    (chosen by the task), then fails with an error that names the lock file.
  - Known, not changed: where a new refresh token's entry is gone (`Logins::put` matches nothing)
    the save returns success and the session takes the token as filed, though the file does not
    hold it; the session is then not kept at the dialog's next opening (N5). On Windows, deleting
    a directory link or junction named `login.<digits>.tmp` with `remove_file` likely fails, and
    the logout then ends with the error that names it (N6, inferred; not run).
- From the fourth review (code review and a security check; "observed" where a probe with a
  400 ms lock wait showed it):
  - L1 (observed): the lock wait ran on a runtime thread, so the save tried again at each use
    held up every token request while another program held `login.lock`, and the saves at the
    end ran one full wait each after the Ctrl-C-cancellable part. Now every save runs on a
    thread for blocking work; the try at a session's next use does not wait for the lock at all
    (chosen by the task instead of an interval between tries: a busy lock fails it at once); and
    the saves at the end run within the same wait as the refreshes, with one bound for all,
    31 s, and give up at Ctrl-C.
  - L1, found by the task's tests: the in-process lock was one mutex for every login file, so a
    change of one file waited for a change of another. It is now per lock file.
  - L2: where the end stopped before the refreshes ended or before every save was tried, it says
    on standard error that a new refresh token may be lost, and that `--login` logs the character
    in again if its next use fails.
- `--list` prints ` N  name` a line each, or says that no character is logged in and how to log
  in. `--logout N` says which character it logged out and how many are left, and deletes the file
  and a stopped write's temporary files with the last. An `N` that is not a number of the list (`0`,
  past the end, not a number) is refused with status 1 and changes nothing, and `--logout` without
  a number says that `--list` gives them. `--login`, `--list` and `--logout` are each used alone or
  with `--verbose`, else status 2. `--logout` takes its number as an optional value, shown in the
  help as `--logout [N]`.
- The dialog reads `login.json` and `sso.json` each time `g` opens it, so a character logged in
  while the view runs is offered; a character already in use keeps its login and its access token,
  where the file still holds that login's refresh token: a character logged out and in again
  meanwhile gets a new session, whose saves the old one's would otherwise overwrite.
  Without a character or without `sso.json` it says "Not logged in to EVE. Run eve_trader --login,
  then press g again" as before, and opens nothing.
- For each character a task off the view's thread refreshes its access token where needed, asks
  `GET /characters/{character_id}/location/` and counts the jumps, then asks
  `GET /characters/{character_id}/online/`, each with the access token as a bearer token (marked
  sensitive and not logged), through the client's own sending, so the requests are spaced by the
  rate-limit group of their route and sent again after a server error, as other GETs are. From the
  review: the two are asked at once; a request with a bearer token, these and the waypoint's, goes
  through a client of its own that follows no redirect, a 3xx being an error, and sends over HTTPS
  only (the tests' local stand-in opts out). Closing the dialog stops the tasks, and what a closed
  dialog's tasks report is ignored; a refresh of the access token, and the save of a new refresh
  token, run on a task of their own that closing does not stop, so that the token is not lost.
- The jumps are counted on the static data's gates (ADR 0008), from the character's system to the
  first waypoint's, with `distances` of `graph.rs`, the shortest with no floor and the safe one
  with a floor of 0.5, Zarzakh never passed through and the ends of any security. A system the map
  lacks, as in wormhole space, is `?` with "its system has no gates on the map"; no route is `none`.
- Where a login cannot be refreshed or ESI refuses or fails a request, the dialog shows `?` and a
  short reason under the character, one line where the location and the status have the same
  reason: "the login could not be reached, w has the log", "the login was refused: --login again",
  "ESI answered 403: --login again" (a token without the scopes is expected to get a 403 or 401,
  recalled), and the like; the log has the error, made printable and cut.
- A character whose status could not be read is not dimmed: `g` or Enter sets its route, as
  before the dialog, rather than asking again, which would fail the same way. One whose status is
  still being asked is not sent to by `g` or Enter, which say so and point to `G`. `G` keeps the
  dialog open, whatever the answer; `g` and Enter close it as the route is started. Esc while
  waypoints are being set also stops them, so that the dialog's Esc sends nothing more.
- On `g` again on a dimmed character the view asks only the status. Where ESI still says it is not
  in game, the view says so with the time its answer stops being current (`Expires` against
  `Date`, the client's usual reading; the machine's time zone, `HH:MM:SS`), and, where the answer
  before it was still current when asked, that it is still that answer. Where ESI now says it is
  in game, the character is no longer dimmed and the next `g` sets the route.
- The route's text and the line after it name the character: "Setting 2 waypoints: A, B for
  Name", "Set 2 waypoints: A, B for Name".
- The dialog's footer is "Up, Down select  g, Enter set the route or ask again  G set it anyway
  Esc close"; the list's footers are as before. The WASM build has no dialog: its key, actions and
  events are left out there, and it builds as before.
- Unverified: ESI's location and online routes, their scopes, their answers
  (`solar_system_id`, `station_id`, `structure_id`, `online`), their cache times (about 5 s and
  60 s, recalled), their rate-limit group and cost, what they answer for a character not in game
  or for a token without the scope, and whether the dialog's jumps match the game's route lengths
  (P13-4). Tested against a local stand-in for ESI and one for the SSO only.

## Consequences
- The program holds a credential for the first time. Its storage, the callback listener and the
  text the SSO returns are reviewed for security.
- A login opens the way to structure names and access (ADR 0009), not part of this decision.
- The details of the waypoint request that the P13-2 section lists as unverified stay so; with the
  character not in game the game sets nothing though ESI answers with success (seen there).
- The application's client ID is not secret under PKCE (recalled; the login worked with PKCE and no
  client secret, below); it is kept in `sso.json`, outside the repository.
- Checked by the user on 2026-12-10 against EVE: the developer site accepted the callback
  `http://localhost:8642/callback` for an application registered with the scopes
  `esi-ui.write_waypoint.v1` and `esi-location.read_location.v1`. `--login` completed with PKCE and
  no client secret: EVE's login page listed only the scope the program asked for (the waypoint
  scope), the code exchange succeeded, the program named the character from the token (name and
  character ID, from `sub` and `name`), and `login.json` was written with mode 0600 (seen with
  `ls` by the orchestrator). So the two endpoints (`https://login.eveonline.com/v2/oauth/authorize/`
  and `https://login.eveonline.com/v2/oauth/token`) and the `redirect_uri` in the exchange are as
  used.
- Still recalled and **unverified**: that the developer site checks the callback exactly, the token
  response's other fields, the token's lifetime, whether a refresh hands out a new refresh token
  (a refresh succeeded, see P13-4), and the token's signature, which is not checked by design.
  `--logout` with a real login was run by the user on 2026-12-10: afterwards `g` said that there
  is no login.
- Anyone on the machine can connect to the callback's port while `--login` waits. A request without
  the login's `state` is refused and the login goes on, so such requests can end it only by their
  number (32). The code alone is of no use without the verifier (PKCE).

## Alternatives
- Copying station names in route order to the clipboard, without a login: not chosen.
- Showing the route in the program only: not chosen.
