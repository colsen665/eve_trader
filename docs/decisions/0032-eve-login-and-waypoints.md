# 32. EVE login and waypoints

- Status: Accepted
- Date: 2026-12-08
- Chosen by: user on 2026-12-08 for setting routes in the game through an EVE login and ESI
  waypoints, a deal's from and to as one entry, and the favorites as a list of waypoints; plan for
  the rest

## Context
ADR 0009 left the EVE login out as needing a registered application and token storage. Setting the
autopilot needs it: recalled from ESI's documentation and not checked here, `POST
/ui/autopilot/waypoint/` takes a destination (system, station or structure), whether to clear the
other waypoints, and whether to add at the start, and needs the scope `esi-ui.write_waypoint.v1`.
EVE's SSO is OAuth 2.0; for a program that cannot keep a secret it offers the authorization code
flow with PKCE, and the callback URL is fixed when the application is registered (recalled, not
checked).

## Decision
- The program logs in to EVE's SSO with PKCE and the waypoint scope only. In the terminal, the
  browser is sent to the login page and the callback is answered on a loopback port fixed by the
  registration (plan). The application is registered by the user. Its client ID is kept in a
  local, gitignored file, not in the repository (chosen by the user on 2026-12-08), so a build from
  the published code needs an application of its own.
- The refresh token is kept in the data directory, readable by the user alone, and a key or option
  logs out and deletes it (plan). The access token is held in memory only.
- A key in the list sets the selected deal as one entry: its source station, clearing the other
  waypoints, then its destination station. Chosen by the user.
- A key in the favorites list (ADR 0031, which replaced the window) sets every favorite as
  waypoints, in the favorites' order, source then destination of each, with a station that repeats
  the one before it left out. Chosen by the user for the list from the favorites; plan for the
  order.
- The terminal comes first; the page follows in its own task, with its own security review (plan).

## Consequences
- The program holds a credential for the first time. Its storage, the callback listener and the
  text the SSO returns are reviewed for security.
- A login opens the way to structure names and access (ADR 0009), not part of this decision.
- Whether a waypoint is set when the character is not in game, and what ESI answers then, is
  **unverified**.
- The application's client ID is not secret under PKCE (recalled); where it is kept, tracked in the
  repository or in a local file, is asked of the user before P13-1 starts.

## Alternatives
- Copying station names in route order to the clipboard, without a login: not chosen.
- Showing the route in the program only: not chosen.
