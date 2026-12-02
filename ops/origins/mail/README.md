# Account email relay

The optional relay delivers registration and password recovery through the existing
sendmail interface. The Debian host needs the `msmtp` package and system CA roots.
Install `send-account-mail` as root with mode 0755 at
`/usr/local/libexec/tbg-origins/send-account-mail`. Install `account-relay.conf`
in `/etc/systemd/system/tbg-origins-authority@.service.d/` for the live slot authorities. The legacy bootstrap copies the existing `tbg-origins.service.d/account-relay.conf` into the template when present.

Provision `/etc/tbg-origins/account-msmtprc` as mode 0640, owned by root and the game group.
Store the password separately in the root-only mode-0600 file
`/etc/tbg-origins/account-relay-password` through a private input channel. Use one `account default` with the relay's
`host`, `port`, `user`, `from` and `from_full_name`. Set
`auth on`, `tls on`, `tls_starttls on`, `tls_certcheck on`,
`tls_trust_file /etc/ssl/certs/ca-certificates.crt` and `set_from_header on`.
Use the verified sender identity approved by the provider. Leave message logging
disabled. Systemd passes a read-only copy of the password to the service on startup.

After installing the drop-in, reload systemd and gracefully restart the game
when the world is clear. Check the HTTPS endpoint `/account/options` and test
registration and recovery on a controlled mailbox. An HTTP 202 acknowledges
a request. The subsequent confirmation and sign-in exercise delivery and the
account transition. When rotating the secret, atomically replace the credential
file and restart the service to load the new value.

## Public verification on December 2, 2026

The installed Origins 0.3.0 service negotiated TLS 1.3 with the relay and
received SMTP authentication status 235. The public HTTPS options endpoint
advertised email registration. Both the confirmation and recovery messages
arrived in the owner's designated mailbox using a dedicated test alias.

| Public operation | Result |
| --- | --- |
| Request registration, apply the delivered proof | 202, 204 |
| Sign in, sign out | 200, 204 |
| Request recovery, apply the delivered proof | 202, 204 |
| Sign in with the previous password, then the replacement | 401, 200 |
| Character and appearance comparison, final sign-out | Same character and appearance, 204 |
