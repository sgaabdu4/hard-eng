(() => {
  // A video call sends packets that no proxy carries. With no server and only relays allowed, the engine sends none.
  if (typeof RTCPeerConnection === "function") {
    const closed = (given) => ({ ...given, iceServers: [], iceTransportPolicy: "relay" });
    const { setConfiguration } = RTCPeerConnection.prototype;
    RTCPeerConnection.prototype.setConfiguration = function (given) {
      return setConfiguration.call(this, closed(given));
    };
    const { getOwnPropertyDescriptor: read, defineProperty: set } = Object;
    for (const name of ["RTCPeerConnection", "webkitRTCPeerConnection"]) {
      const own = read(window, name);
      if (!own) continue;
      const value = new Proxy(RTCPeerConnection, {
        construct: (kind, [given], made) => Reflect.construct(kind, [closed(given)], made),
      });
      set(window, name, { ...own, value });
      value.prototype.constructor = value;
    }
  }
  if (window !== window.top) return;
  const kept = { errors: new Set(), seen: new Set(), asked: new Set(), hasBadDate: false };
  Object.defineProperty(window, Symbol.for("hard-eng"), { value: kept });
  // Safari on a phone has these names, and this engine lacks them.
  const LACKS = [
    [
      window,
      "ApplePaySession AudioSession Credential DigitalCredential GPU ImageCapture MediaKeys MediaRecorder PaymentRequest PictureInPictureWindow PublicKeyCredential QuotaExceededError RTCRtpScriptTransform RemotePlayback WebTransport orientation webkitSpeechRecognition",
    ],
    [
      Navigator.prototype,
      "audioSession canShare clearAppBadge credentials gpu requestMediaKeySystemAccess setAppBadge share",
    ],
    [Document.prototype, "exitPictureInPicture pictureInPictureEnabled"],
    [HTMLVideoElement.prototype, "requestPictureInPicture"],
    [HTMLMediaElement.prototype, "remote setMediaKeys setSinkId"],
  ];
  for (const [owner, names] of LACKS) {
    for (const name of names.split(" ")) {
      if (name in owner) continue;
      Object.defineProperty(owner, name, {
        configurable: true,
        get: () => void kept.asked.add(name),
        set(value) {
          Object.defineProperty(this, name, {
            configurable: true,
            writable: true,
            enumerable: true,
            value,
          });
        },
      });
    }
  }
  const { parse } = Date;
  const read = (given) => {
    if (typeof given === "string" && Number.isNaN(parse(given))) kept.hasBadDate = true;
  };
  Date.parse = (given) => {
    read(given);
    return parse(given);
  };
  window.Date = new Proxy(Date, {
    construct: (kind, given, made) => {
      if (given.length === 1) read(given[0]);
      return Reflect.construct(kind, given, made);
    },
  });
  Date.prototype.constructor = window.Date;
  let seed = 1;
  // The same values as in the pass with Chrome, so that a page that picks by chance picks the same.
  Math.random = () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let mixed = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    mixed = (mixed + Math.imul(mixed ^ (mixed >>> 7), 61 | mixed)) ^ mixed;
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
  };
  const LONG = 200;
  // The words for a request that found no answer, and for a script of another site.
  const OTHERS =
    /^(Script error\.?|TypeError: (Load failed|cancelled)|AbortError: .*)$|access control checks|network connection was lost/;
  // The engine writes the words of these errors. Any other text can hold data of the page.
  const OWN = [ReferenceError, TypeError, SyntaxError, RangeError];
  const keep = (error, message) => {
    const text = (error instanceof Error ? `${error.name}: ${error.message}` : message).replace(
      /\s+/gu,
      " ",
    );
    if (OTHERS.test(text)) return;
    const isOwn = !(error instanceof Error) || OWN.some((kind) => error instanceof kind);
    kept.errors.add((isOwn ? text : error.name).slice(0, LONG).toWellFormed());
  };
  addEventListener(
    "error",
    (event) => event instanceof ErrorEvent && event.error && keep(event.error, event.message),
    { capture: true },
  );
  addEventListener(
    "unhandledrejection",
    (event) => event.reason instanceof Error && keep(event.reason),
  );
})();
