FROM alpine:latest
RUN apk add --no-cache ca-certificates
ENV JSONRPSEE_ALLOW_INSECURE=true

COPY ./target/x86_64-unknown-linux-musl/release/agent /usr/bin/hydrakube-agent
ENTRYPOINT ["/usr/bin/hydrakube-agent"]
