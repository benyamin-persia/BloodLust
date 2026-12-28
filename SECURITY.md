# Security

Please report a problem through
[private vulnerability reporting](https://github.com/yappologistic/BloodLust/security/advisories/new),
not in a public issue. Only the newest release gets fixes.

## What BloodLust has to withstand

Links, answers from servers, file names, playlists, web pages and other programs on the computer are
all untrusted. Worth a report is anything that makes BloodLust

- write or delete a file outside the folders it was given
- write over a file without a question
- add or control a download for a web page, or for a program without the key
- send a password, a cookie or a link to a server that has no business with it
- take a broken or mixed file for a good one

## What it does about that

- The core, which decides about all of this, declares its rights, and the compiler refuses anything
  beyond them. The network is not among them.
- Names from the network are cleaned for every system before they become file names.
- Certificates are checked by the system's own rules.
- A login and cookies go to the host they are for and to no other, also when it redirects.
- The door for the browser listens on this computer only, wants a key, and refuses web pages.
- Passwords are in the keyring of the system and in no file or log of ours.
