# How the computers talk to each other

Up to four computers play together. One opens the game (the host), the others join it (guests). Everything goes directly between host and guest over UDP. There is no game server. The code is in `crates/fight_net`.

## Ports

- One port for everything, for host and guest, near and far: **UDP 27800**. Further copies on the same computer take 27801, 27802 or 27803. If all four are taken, the system chooses one. Behind a firewall such a host may not appear in the list; the lobby then shows the address with its port, and a friend can type both.
- 27783 to 27875 are unassigned in the [IANA registry](https://www.iana.org/assignments/service-names-port-numbers/service-names-port-numbers.xhtml) (checked on 2027-01-01). Unassigned is not the same as reserved for us; only a registration would do that. The ports lie below the ranges that systems give out by themselves and below the range WSL keeps on Windows.
- Packets have at most 1200 bytes, so they are never split on the way.

## Finding each other without touching the firewall

Desktop firewalls drop packets nobody asked for, but let answers through. So both sides speak first, always from port 27800 to port 27800:

- A searching guest knocks, and a host with a free place announces its game, at every address of their own network. The first rounds take 2 seconds each; after ten seconds a round takes 10 seconds, which keeps the firewall open for friends who start later. The packets are spread out evenly.
- This covers private networks with up to 1022 addresses. In larger ones only the 254 nearest addresses are tried, and in public address ranges none. Broadcasts go out as well, once a second. With several network cards the one that leads to the internet and a home network come first; WSL, VPN and virtual machines are searched more slowly, and so is port 27801 of the neighbours. In total a game never knocks at more than 170 addresses a second.
- As soon as one side hears the other, the game is in the list. The guest joins from the port it searched with. Nobody is searched for once the room is full.
- With a **team word** the games also leave encrypted notes on ntfy.sh with their addresses (IPv6, and those inside the building). Both then write to each other directly. This helps in large networks and between two Wi-Fis that have IPv6.

## Packets

Numbers are little-endian. Every packet starts with `SHDW`, the protocol number (6), a fingerprint of the fight rules and the kind of packet. Any version can read this much, so that different versions can tell each other.

| Kind | From | Content | Protected |
|---|---|---|---|
| 0 Announcement | host | host number, name, open or not, people, places, needs a word, cookie | no |
| 1 Knock or Hello | guest | Hello: attempt, cookie, first handshake message; both padded to 128 bytes | no |
| 2 Reply | host | attempt, connection number, second handshake message | no |
| 3 Refused | host | attempt, reason (full, wrong word) | no |
| 4 Finish | guest | connection number, third handshake message with name and fighter | inside |
| 5 Sealed | both | connection number, counter, encrypted lobby, start, fight or farewell | yes |
| 6 Meeting | both | addresses and announcement, only inside notes on the board | by the note |

Kinds 0 to 4 end with a checksum. It only finds accidents; it protects nothing.

## Joining

1. The guest knocks; the host answers with an announcement and a **cookie**, a keyed BLAKE2s hash of the guest's address and the time. The host remembers nothing for it.
2. The guest sends a Hello with the cookie. Only now, when the guest has proven that it receives packets at its address, does the host calculate anything. A cookie lasts 30 to 60 seconds.
3. Reply and Finish complete a [Noise](https://noiseprotocol.org/noise.html) handshake, `Noise_XXpsk3_25519_ChaChaPoly_BLAKE2s`, from the `snow` library. All its keys are new each time and forgotten afterwards. Version, host number and "needs a word" are part of it, so changing them on the way makes it fail.
4. The guest gets a place only after a correct Finish.

With a team word, the pre-shared key comes from the word: Argon2id (19 MiB, 2 rounds), then a labelled BLAKE2s hash, separate from the key for the notes. Without a team word it is a fixed, public value.

Why not the simpler NN pattern? A team word can be guessed, a real key cannot. With the word in the first message, anybody who listens could try words at home; with the word in the host's reply, anybody who asks could. In XXpsk3 the guest proves the word last, and the host shows nothing to those who do not know it.

## After joining

- Every packet is sealed with ChaCha20-Poly1305. Each direction has its own key, the counter is the nonce, and the header is authenticated as well.
- A window of 2048 counters refuses repeated packets and accepts late ones.
- A connection ends after 2^48 packets, which would take thousands of years. Every new connection has new keys, so there is no rekeying in between.
- Farewells are sealed too. Nothing outside of sealed packets can change or end a running game.

## Protected against whom

| Somebody who ... | without team word | with team word |
|---|---|---|
| listens on the Wi-Fi | sees that you play, host name and free places; not names of guests, moves or keys | the same |
| sends forged, changed or repeated packets | cannot disturb a running game | the same |
| wants to join | can, if there is a free place | cannot |
| sits in between and passes everything on (fake access point, ARP tricks) | **can read and change everything** | cannot, unless the word is guessed |
| sends floods from false addresses | gets no seat and no memory; never gets an answer longer than the question | the same |

Limits on purpose: names have at most 32 bytes and no control characters, every list in a packet has a maximum, at most 32 handshakes wait at once. Answers to strangers: 60 a second for each address, 1000 in total. New handshakes: 10 a second for each address, 40 in total.

## Not protected

- Without a team word nobody knows who is really on the other side. Use a team word when you do not trust the Wi-Fi.
- Somebody on the same Wi-Fi can keep you from **joining** with forged refusals or announcements, and can always jam the Wi-Fi itself. They cannot get in that way.
- A short or common team word can be guessed. Who runs the note service, or pretends to be the host while you join, can try words against what they see. Every try costs Argon2 work, but a word from a dictionary does not survive that. Use something a stranger would not think of.
- Windows and Mac ask the player whether the game may use the network. See the README.
- Friends are trusted: who has joined can play badly on purpose, or send false moves of their own fighter.
- Host and guests see each other's addresses, as in every direct connection.
- Guest and office Wi-Fis that keep computers apart cannot be opened by any game. Use a phone hotspot.

## The note board

The address of the service stands once, in `notice_board.rs`. A note has about 500 characters. A searching guest posts once a minute, after ten minutes every five minutes; a host posts when something changes or somebody searches. The service allows 250 messages a day from one home. It learns your internet address, when you play, and a topic name that is made from the word by Argon2; not the word, names or addresses in the notes. Notes are marked not to be stored. Without a team word nothing is sent there. When the service is down, friends on the same Wi-Fi still find each other as described above.

## Older versions

Version 3 (protocol 5) searched on port 27801. A host therefore also announces itself there, and answers old guests with a refusal that carries its version. An old host answers a knock in the same way. So both sides show "another version". Version 3 does not open its own firewall, though: where a firewall blocks it, it stays silent and the new game says that the other one did not answer.
