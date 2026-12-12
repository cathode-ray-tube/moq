# @cathode-ray-tube/moq-secure-watch

A modified fork of [`@moq/watch`](https://www.npmjs.com/package/@moq/watch) for watching MoQ broadcasts with a [`MoQ-Secure`](https://www.npmjs.com/package/@cathode-ray-tube/moq-secure) decrypter.

This package is designed to work with the companion package [`@cathode-ray-tube/moq-secure-publish`](https://www.npmjs.com/package/@cathode-ray-tube/moq-secure-publish). Use the publisher’s example to publish a broadcast, then use this package’s example to watch it. The relay, broadcast name, key ID, key bytes, and signing configuration must match the publisher’s settings.

## Example

Save this as an HTML file and serve it from a local web server. Enter a relay URL and broadcast name, then select **Watch broadcast**.

```html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>MoQ subscriber</title>
    <style>
      body {
        max-width: 960px;
        margin: 2rem auto;
        padding: 0 1rem;
        font-family: sans-serif;
      }

      label {
        display: block;
        margin: 0.75rem 0;
      }

      input {
        margin-left: 0.5rem;
      }

      canvas {
        display: block;
        width: 100%;
        max-width: 960px;
        aspect-ratio: 16 / 9;
        background: black;
      }

      #status {
        white-space: pre-wrap;
      }
    </style>
  </head>
  <body>
    <h1>MoQ subscriber</h1>

    <label>
      Relay URL
      <input
        id="url"
        type="url"
        placeholder="https://relay.example/path"
        size="45"
      />
    </label>

    <label>
      Broadcast name
      <input id="name" value="me.hang" />
    </label>

    <button id="subscribe">Watch broadcast</button>

    <canvas id="video"></canvas>
    <pre id="status">Not watching</pre>

    <script type="module">
      import * as Watch from "https://esm.sh/@cathode-ray-tube/moq-secure-watch";
      import { Signal } from "https://esm.sh/@moq/signals";
      import {
        InMemoryKeyStore,
        MoqSecureDecrypter,
      } from "https://esm.sh/@cathode-ray-tube/moq-secure";

      const ENCRYPTION_KEY_HEX =
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

      const BROADCASTER_PUBLIC_KEY_HEX =
        "979048b871cf41f78d4a1ca343ebe84dbbcd9dd7205302ba0b3711febb0e4d061170c5c63f4cd80cab9b3155d43ac6c461eb19606d016fac33f6ed061337ab21fa034ec2691624495e76c8a50e520c3d9f73f7e6509e5fb9b7c800b5f9d8f466815d2c08cae9d0a67e34e60c9a41dfc7dad1987b20f9d3fa7bf8bcb3a5ddbf06620048f5a41476d563454a772eb3ba6127d373361f7c718a4993902b3c603c5105eee7cf1c976b086819c4d61e6126a42652aa53b675838cf3e8874d69b712fa5e1ff3cff2728eab4727c86d6fa3bcd55fd7a0ef70e541c856b10df9e14dc3b60db07bfe301ccacb91accd52836fd5e9865c8695b0b5b858ff0ac8c8fc3f6d8afc23d8823f8de403821b70defb56614010e6d0594c6ad666ef8493656fcdccd88f303637db6d70f920628263fae21e432cf7b6ccf5b02ef6390d69d274ee16abd6f27778e75c6d185614ce1863949aba1721458e7dfa264bc3fe608b31ceaeaf7716272ee43ca259f2980d75b63b5bd6b1a9ad4de653ef466d64bc9120aa6e1a6bb8755f58d36e9a6af3f604221285e34e44f86702220d340d5735d1ad29232898c23e24970690e4ca7eb3f69dff2c763d030682aa11a2382a585de5bf3d61faeb18d4d09c46c65aecfb3f8d1e4c025c88194ed1caf5d76a198399537c1cc3854590c3c2c4200a8a26b39e005a452a5f9793d2d30002dacec0940c15d97aedbccf62eab4b7c5a7ce2660eb6081d67e02b13464aed5dabd1b26a353e4eeb639b8a10a16d752c3393442d37f9e5dc8b85456ec33d5832f0d09b4c2447c99e1a0735bed4418fac46e1a9bd1226b56a5aa2df58e3d5fdc2285d7ec885c2bf9a3e11abe7a631fde871a7574f6666dafcd0913275c4eab3b60d7a8a179b438a1d10719b2a08c32af526afca473af09e4523a76c8332fc673f91d42f5e1245c5deed1ad2217a7f9284958656abdb8b27690d862ddef28f3c2f76c13c21067090fa93567fb4ff17e31bc112c71ec1ee4141f1a706aff83a4b57f952e7fc4c33d7c47201e6a232f464456a42d4457f3acd7e1ae55d2b8bed1e159272057436fc094f56c01d63fb2ac54a2f842ec19aad7bab6efbf2df8f37dffcda35272de1edca6ebcfbd441966479b411447032799ab93b2ac5d81f72533bc9433cbf8df1592e9ddf39318fde29d2b9f710721c2685a1077a07725406cfcda586b3c1f99738f1b9ef24594b7596ba03f41db1df85d1de160341a3f40da7087c60a87fcbdb76f3aa0a8d1b48c280ff47673de25c686103593d8e45abad628276def896b4c7427d7c13c6efe066d353ac5a5f86dc512b844af65748cb54417e6b275a134b7aa9b6ce862e6a342498c54bf3b41811b9845f9cc5e15b8628ef67aa7ada9ebac6e69cb429753b7264dc6c1b512583d43f894d5625aae4fe6343981fcc7de0f56ba61909ab3a7893cff39a62e390e5886da1744ecbdc3d032de138543bb98e32ef3e4a3c7b019c2075cb4f3ac7b0eac91f6a3e0c9207be59b22c4784063c0d97a5aa589eabe5b97422f53f12d74dc7866ff2b7f7079c1b9d3761e7d2842c83caa1b93be830eacbc37b9f1e772965ce445afa3757a38bf432156aae8facec8adaf958ab60d8f535609955190662ddd76692af5503a750c27cf715d62e08ae692e68b4432edb04248dad9fdb02eb18fa307ae66a52037f349f36b8cf37b6288012126a4c5e6ed27407edb739a00fb490046b52c9c7325ecdb0265c24c782f6b1c0b7ba7256a8eb92e488fc33a80f365c943e6efbcd4dc45d0d239704093d1e216c71ad321f102a4320414e27a11113851572179ed9f3e3c3bc2706e746299d3286eafbf7b274558c33383bd6de88c381d3c73373989ee011e1461b5e6a3cbcac7b119ece4ae4f041455b5e9429d1df248e9182216dbf9ef6434ebcf9ad6d727cba356892e45df3a44879675a91ae94077bf51405ac19b5f89c945156938ac44b2ea7340915b120e249b2dab8e7d64acfdae8006858285c466286e0241b222100d812a7fd973897cc30862fb45c77299f2916b8347df4d8c729c9e568a32630fc1ec40cec18f776c4bb5d3393c82920f9e2fc4f9a0d2bd29799fb5b9834f0f142efe3fd665be36d534ed1af27e6cfe2361a13061e1146e1af4aa809034a50972a3d261c8b0875bab39bbd4348cfad7822006af31772430b614862d49ebe37ed12a66976cc893c56e87e69552c4dfaaa2810ff603b268034160d2b1c72785589cf6758bb48360c888ed02438484024140233fb1ed5e1688a2aaeb3087de37aa43207857d4489c12603b662d5313be81ff332777b74ee73d956544a4cce1ca200b4dec91e4fb1497f34155c45e63f720b43a21601c42dab12d0068befdfdae4cbed3093c24102f6b3be2f9a9f67fc1070eff5a96f95b418086d01809f68e472eab01399020597e2c00d72713df0ede1de3f95504aa6e50f091c12561277f45c0b13670713fa62eb212ec7bb8f9fd8e4cd7851ed1b1a7ef6bbfc706e106dd212d9f727a11553d9d8ca7142cb860f0feb7a98a89f89aec7872c194f64f13e9ea34f8087f9260f5fc232adac3e831225f0ba85e3390736a9bf78d088776c6450658d65c7bafe39e4ea47626f39ba37e91f6f36722e4926c49fcb9d7929fe328cf160b8d02b611d6e93e4c1c464849f0b9d8e9bc2114a9f98f1f3bdc482632dd4f40bfe185681f9f421f517ed028787edb8ec7db3b11ad90c1ca3fa6d0ccfb5713ffc294ac481f06bd80ee";

      const KEY_ID = 1;

      const status = document.querySelector("#status");
      const subscribeButton = document.querySelector("#subscribe");
      const canvas = document.querySelector("#video");

      let connection;
      let player;

      function fromHex(hex, label) {
        if (!/^(?:[0-9a-fA-F]{2})+$/.test(hex)) {
          throw new Error(`${label} must be an even-length hexadecimal string.`);
        }

        return Uint8Array.from(
          hex.match(/.{2}/g),
          (byte) => Number.parseInt(byte, 16),
        );
      }

      function closePlayer() {
        player?.close();
        player = undefined;

        connection?.close();
        connection = undefined;
      }

      subscribeButton.addEventListener("click", () => {
        subscribeButton.disabled = true;
        closePlayer();

        try {
          const urlText = document.querySelector("#url").value.trim();
          if (!urlText) throw new Error("Enter a relay URL.");

          const url = new URL(urlText);
          const name = document.querySelector("#name").value.trim();
          if (!name) throw new Error("Enter a broadcast name.");

          const encryptionKey = fromHex(
            ENCRYPTION_KEY_HEX,
            "ENCRYPTION_KEY_HEX",
          );
          const broadcasterPublicKey = fromHex(
            BROADCASTER_PUBLIC_KEY_HEX,
            "BROADCASTER_PUBLIC_KEY_HEX",
          );

          if (broadcasterPublicKey.length !== 1952) {
            throw new Error(
              `Expected a 1952-byte ML-DSA-65 public key; got ${broadcasterPublicKey.length} bytes.`,
            );
          }

          // Avoid logging the full URL because its query string might contain credentials.
          console.info("[moq:watch] connecting", {
            url: `${url.origin}${url.pathname}`,
            name,
            at: new Date().toISOString(),
          });

          const keyStore = new InMemoryKeyStore();
          keyStore.setKey(KEY_ID, encryptionKey);

          const decrypter = new MoqSecureDecrypter({
            keyStore,
            broadcasterPublicKey,
          });

          connection = new Watch.Net.Connection({
            url,
            enabled: true,
          });

          player = new Watch.Player({
            origin: connection.origin,
            probe: connection.probe,
            name: Watch.Net.Path.from(name),
            canvas,
            muted: new Signal(false),
            decrypter,
          });

          status.textContent = `Player created for ${name}; waiting for media.`;
          console.info("[moq:watch] player created", {
            name,
            at: new Date().toISOString(),
          });
        } catch (error) {
          console.error("[moq:watch] setup failed", error);
          status.textContent =
            `${error?.name ?? "Error"}: ${error?.message ?? error}`;

          closePlayer();
          subscribeButton.disabled = false;
        }
      });
    </script>
  </body>
</html>
```

## Configuration notes

- **Relay URL:** Enter the relay URL in the page; no relay URL is preconfigured.
- **Broadcast name:** Use the name of the broadcast you want to watch.
- **Encryption:** The key ID and key bytes must match the publisher’s configuration.
- **Signing:** This example verifies `ML-DSA-65` signed frame payloads.
