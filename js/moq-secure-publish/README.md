# @cathode-ray-tube/moq-secure-publish

A modified fork of [`@moq/publish`](https://www.npmjs.com/package/@moq/publish) that adds encryption and signing through [`@cathode-ray-tube/moq-secure`](https://www.npmjs.com/package/@cathode-ray-tube/moq-secure).

This package is designed to work with the companion package [`@cathode-ray-tube/moq-secure-watch`](https://www.npmjs.com/package/@cathode-ray-tube/moq-secure-watch). Use this package to publish a broadcast and the companion package to watch it.

## Example

This example publishes screen video, encrypts using `ChaCha20-Poly1305` and signs using `ML-DSA-65`. Enter a relay URL and broadcast name, then select **Start screen and publish**. Use the same relay, broadcast name, and key settings in the watch example.

Save as `index.html` and serve it from a local web server.

```html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>MoQ publisher</title>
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

      #status {
        white-space: pre-wrap;
      }
    </style>
  </head>
  <body>
    <h1>MoQ publisher</h1>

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

    <button id="start">Start screen and publish</button>
    <button id="stop" disabled>Stop</button>
    <pre id="status">Not started</pre>

    <script type="module">
      import * as Publish from "https://esm.sh/@cathode-ray-tube/moq-secure-publish";
      import {
        EncryptionType,
        InMemoryKeyStore,
        MoqSecureEncrypter,
        SignatureType,
      } from "https://esm.sh/@cathode-ray-tube/moq-secure";

      // DEMO ONLY: values embedded in browser code are visible to users.
      // Use different material for encryption and signing.
      const ENCRYPTION_KEY_HEX =
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

      // The 32-byte ML-DSA-65 raw seed from earlier.
      const SIGNING_PRIVATE_SEED_HEX =
        "6f4c2a1098b7d5e3c1f0a6b482706e5d3c2b1a09f8e7d6c5b4a39281706f5e4d";

      const KEY_ID = 1;

      const status = document.querySelector("#status");
      const startButton = document.querySelector("#start");
      const stopButton = document.querySelector("#stop");

      let connection;
      let origin;
      let broadcast;
      let screen;
      let capture;
      let encoder;

      function fromHex(hex, label) {
        if (!/^(?:[0-9a-fA-F]{2})+$/.test(hex)) {
          throw new Error(`${label} must be an even-length hexadecimal string.`);
        }

        return Uint8Array.from(
          hex.match(/.{2}/g),
          (byte) => Number.parseInt(byte, 16),
        );
      }

      function stopPublishing() {
        encoder?.close();
        capture?.close();
        screen?.close();
        connection?.close();

        encoder = undefined;
        capture = undefined;
        screen = undefined;
        connection = undefined;
        broadcast = undefined;
        origin = undefined;

        stopButton.disabled = true;
        startButton.disabled = false;
      }

      startButton.addEventListener("click", async () => {
        startButton.disabled = true;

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
          const signingPrivateKey = fromHex(
            SIGNING_PRIVATE_SEED_HEX,
            "SIGNING_PRIVATE_SEED_HEX",
          );

          const keyStore = new InMemoryKeyStore();
          keyStore.setKey(KEY_ID, encryptionKey);

          const encrypter = new MoqSecureEncrypter({
            keyStore,
            signingPrivateKey,
            signingAlgorithm: SignatureType.ML_DSA_65,
            keyId: KEY_ID,
            encryptionType: EncryptionType.CHACHA20_POLY1305,
            nSigned: 1,
            padLen: 0,
          });

          // Create the screen source within the click handler so the browser
          // can request screen-capture permission from a user gesture.
          screen = new Publish.Source.Screen({ enabled: true });
          origin = new Publish.Net.Origin.Producer();

          connection = await Publish.Net.Connection.connect({
            url,
            publish: origin.consume(),
            consume: origin,
          });

          broadcast = new Publish.Broadcast({
            origin,
            enabled: true,
            name: Publish.Net.Path.from(name),
          });

          const video = new Publish.Signals.Computed(
            (effect) => effect.get(screen.out.source)?.video,
          );

          capture = new Publish.Video.Capture({ source: video });

          encoder = new Publish.Video.Encoder("video/hd", {
            broadcast,
            capture,
            enabled: true,
            encrypter,
          });

          stopButton.disabled = false;
          status.textContent =
            `Publishing ${name}\nTrack: video/hd\nWaiting for a subscriber…`;
        } catch (error) {
          console.error(error);
          status.textContent =
            `${error?.name ?? "Error"}: ${error?.message ?? error}`;
          stopPublishing();
        }
      });

      stopButton.addEventListener("click", () => {
        stopPublishing();
        status.textContent = "Stopped";
      });
    </script>
  </body>
</html>
```

The key shown is a test value only. Use a securely generated key for real broadcasts, and configure the viewer in `@cathode-ray-tube/moq-secure-watch` with the matching key ID and key bytes. This example publishes video; audio publishing is not currently supported.
