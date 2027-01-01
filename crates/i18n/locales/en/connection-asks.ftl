### What a connection gives up with a weaker SSL mode (SPEC-0016 behaviour 16).
### protected: bundled texts only

conn-asks-ssl-disable = SSL disable: no TLS: the traffic, the password included, crosses the network in plain text; anyone on the way can read and change it. verify-full checks certificate and host name.
conn-asks-ssl-prefer = SSL prefer: the server's certificate is not verified, and on this machine the connection may be plain text: a man-in-the-middle can read and change the traffic. verify-full checks certificate and host name.
conn-asks-ssl-require = SSL require: the server's certificate is not verified: a man-in-the-middle can read and change the traffic. verify-full checks certificate and host name.
conn-asks-ssl-verify-ca = SSL verify-ca: the server's host name is not checked: any server with a certificate from a trusted authority can pose as this one. verify-full checks certificate and host name.
conn-asks-ssl-stronger = Use verify-full
conn-asks-saved-weaker = Connection `{ $name }` saved. { $warning }
conn-asks-not-checked-disable = Not checked: no TLS: the traffic, the password included, crosses the network in plain text; anyone on the way can read and change it
conn-asks-not-checked-prefer = Not checked: the server's certificate is not verified, and on this machine the connection may be plain text: a man-in-the-middle can read and change the traffic
conn-asks-not-checked-require = Not checked: the server's certificate is not verified: a man-in-the-middle can read and change the traffic
conn-asks-not-checked-verify-ca = Not checked: the server's host name is not checked: any server with a certificate from a trusted authority can pose as this one
conn-asks-startup-untrusted = Startup script not run: the project is not trusted
conn-asks-remove-again = Press Delete again to remove connection `{ $connection }`, or choose Delete… again in its menu
