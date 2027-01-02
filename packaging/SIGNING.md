# Signing the Windows download

Windows warns about the download because nobody has signed it. SignPath Foundation signs open-source programs for free.

**What a signature changes**

- Smart App Control: accepts a program signed with a certificate Windows trusts.
- SmartScreen ("Windows protected your PC"): can still warn at first. The warning goes away when enough people have downloaded the game, and nobody can say exactly when.
- Windows shows "SignPath Foundation" as the publisher, not your name.

**Cost:** nothing. **Time:** about an hour for the application. For the answer, SignPath names no time; one other project waited about ten days for a first reply and was refused some weeks later.

## Before you apply

1. Choose an open-source licence for the game and put it into the repository as `LICENSE`. SignPath accepts only licences [approved by OSI](https://opensource.org/licenses), for example MIT. This cannot really be taken back: whoever has a copy under that licence keeps the right to use it.
2. Switch on two-factor sign-in at GitHub.
3. Run the workflow Release builds once with the Windows box on, and try the file it makes. The Windows files published so far were not built there, and SignPath signs only files that GitHub has built.
4. Collect places where other people write about the game: a page on itch.io with comments, a forum, a video, a review. SignPath wants to see that a program is known before it signs it. This is the most likely reason for a refusal of a new game.

## Apply

1. Fill in the form at <https://signpath.org/apply>. It asks for the project, its licence, the download page and the links from step 4.
2. Say openly that the movement data (Carnegie Mellon University) and the bodies (MakeHuman, CC0) are free to use but have no OSI licence, and that voices, sounds and surfaces were made by others, and link to `THIRD-PARTY-LICENSES.txt`. Ask whether that is fine for them.
3. Wait for the answer by e-mail.

## When you are accepted

1. In SignPath, add the trusted build system GitHub.com and link it to the project.
2. Use this artifact configuration:

   ```xml
   <artifact-configuration xmlns="http://signpath.io/artifact-configuration/v1">
     <parameters>
       <parameter name="version" default-value="none" />
     </parameters>
     <zip-file>
       <pe-file path="RiseOfFighters-windows.exe" product-name="Rise of Fighters" product-version="${version}">
         <authenticode-sign />
       </pe-file>
     </zip-file>
   </artifact-configuration>
   ```

3. On GitHub, open Settings, Secrets and variables, Actions, and add:

   | Kind | Name | Value from SignPath |
   |---|---|---|
   | Secret | `SIGNPATH_API_TOKEN` | the token of a user who may submit |
   | Variable | `SIGNPATH_ORGANIZATION_ID` | organization ID |
   | Variable | `SIGNPATH_PROJECT` | project slug |
   | Variable | `SIGNPATH_POLICY` | slug of the release signing policy |

4. For every release, run Release builds with the Windows box on. The workflow waits up to four hours until you approve the signature at SignPath, and then adds the signed file to the release. Without the secret it adds the unsigned file, as today.
5. Change the status in `CODE_SIGNING.md` and the text in the README.

The version in `crates/shadow_powers/icon/windows.rc` and `windows.res` has to be the same as in `Cargo.toml`, otherwise the signing run stops.

## If SignPath says no

Apply again when more people know the game, or buy a certificate, for example [Certum's for open-source developers](https://shop.certum.eu/open-source-code-signing-on-simplysign.html) (49 euros, for persons, not for games that are sold, signed by hand on your own computer).
