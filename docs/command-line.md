# Command line

```sh
bloodlust [links] [options]
```

Without anything, the window opens. With links, they are added: to the program that is already running, or to
the one that starts now.

| Option | What it does |
|---|---|
| `--folder <folder>` | where the files go |
| `--name <name>` | what the file is called, for one link, which is then taken as it stands, without a pattern |
| `--queue <queue>` | the queue that they join, by name |
| `--later` | adds them, and does not start them |
| `--quiet` | adds them without a question |
| `--list` | writes what is in the list |
| `--list --json` | the same for programs |
| `--pause-all`, `--resume-all` | pauses everything that runs, or goes on with everything |
| `--background` | starts in the tray |
| `--self-test` | tries whether BloodLust works on this computer |
| `--self-test window` | the same in a real window |
| `--version`, `--help` | |

A value can also stand behind an equals sign: `--folder=films`.

Upper and lower case make no difference in the name of a queue. When there is no queue of that name,
nothing starts, not even with `--quiet`: BloodLust says so and asks what to do with the links.

`--list`, `--pause-all` and `--resume-all` ask the program that runs, and never open a window. When it
does not run they say so and end with 1, as with every mistake: an option that does not exist or does not
go with the others, or, when BloodLust runs already, a queue that is not there. Everything else ends with 0.

## Does it work here?

`bloodlust --self-test` downloads a file from a small server of its own and compares every byte. It needs
no display and no network. It uses a folder of its own that is deleted afterwards, so your list and
settings are never touched.

`bloodlust --self-test window` does this in a real window, which closes and opens once on its own. It also
tries the tray, shows one notification, and hands itself a `bloodlust:` link, which never reaches a BloodLust
that you have open. It turns *start with the system* on and off again, but only when it is off. When you
have it on, it is left alone.

Both say what works, and end with 1 when something does not.

## Examples

Several files, without a question, for the queue *Night*:

```sh
bloodlust --quiet --queue Night https://example.org/part[01-20].zip
```

The names of all downloads that failed:

```sh
bloodlust --list --json | jq --raw-output '.[] | select(.status == "failed") | .name'
```

## Links that open BloodLust

`bloodlust:add?url=https%3A%2F%2Fexample.org%2Ffile.zip` opens the window with that link. `url` can be
there more than once. Any web page can use such a link, so BloodLust always asks before it adds one.

## Folders

| Variable | What it sets |
|---|---|
| `BLOODLUST_DATA_DIR` | where BloodLust keeps its list and settings |
| `BLOODLUST_DOWNLOAD_DIR` | where downloads go, unless the settings say something else |

Both take a whole path. An empty file called `portable` beside the program does the same as the first: it
puts the list and settings into a folder `data` there.
