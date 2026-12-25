# Pinned scratch builds

Start with three separate clean source trees in a temporary directory. Put these trial scripts in a sibling directory named trial. Nothing here should be installed as a replacement for a simulator.

* base is [sod-forever 0a90ad9](https://github.com/xchewtoyx/sod-forever/tree/0a90ad9c2990603b0a997819f3120f0e482e1348).
* a is [WoWSims Forever 415a7577](https://github.com/wowsims/forever/tree/415a757724d43460a84c04836807abe929685cd1).
* b is [MythicSim b6d65f00](https://github.com/sage3648/mythicsim-forever-engine/tree/b6d65f003679e312a705b68e234e65b95f3aec75). Its public fixtures supply the sample requests for both engines.

Baseline on Linux amd64 with Go 1.21.13, protoc 3.21.12 and protoc-gen-go 1.33.0

```sh
export GOMAXPROCS=4
(cd base && make sim/core/proto/api.pb.go binary_dist/dist.go && make items &&
 go build --tags=with_db -o ../baseline ./cmd/wowsimcli/cli_main.go &&
 GOFLAGS=-tags=with_db go test -count=1 -v -run '^TestForever(Precision|Corruption)' ./sim/mage/dps_mage ./sim/warlock/dps)
python3 trial/run.py base 20000
python3 trial/probes.py base
python3 trial/report.py base >fixturesbase.tsv
```

The Go release control used the [v1.0.138 Linux amd64 CLI](https://github.com/wowsims/forever/releases/tag/v1.0.138) at ./unmodified. The zip SHA256 was 2486117b97fd0c600ce0c9e0437009708909765b2b1c200e6522900bb5489426. The extracted binary SHA256 was 030ebc510276a2b0b3f9ea58a460907baa3b9f8cdfaf93bd8fc9fd2dba6ec490.

```sh
./unmodified version
python3 trial/run.py release 0
python3 trial/probes.py release
python3 trial/report.py release >fixturesrelease.tsv
```

For A use Go 1.27.5, protoc 3.21.12 and protoc-gen-go 1.33.0. Put protobuf v21.12 src/google/protobuf/descriptor.proto in tools/include/google/protobuf. The Go proxy returned 403 for cloudflare/circl. This run used a local copy of its matching v1.6.3 source from codeload.github.com/cloudflare/circl/tar.gz/refs/tags/v1.6.3 under tools/circl. Skip the module replacement when the proxy works.

```sh
cp -a a go-trial
(cd go-trial &&
 protoc -I./proto -I../tools/include --go_opt=Mgoogle/protobuf/descriptor.proto=google.golang.org/protobuf/types/descriptorpb --go_out=./sim/core ./proto/*.proto &&
 make binary_dist/dist.go &&
 go mod edit -replace=github.com/cloudflare/circl=../tools/circl &&
 python3 ../trial/adapt.py &&
 gofmt -w sim/core/trial.go sim/core/character.go cmd/wowsimcli/cmd/sim_request.go &&
 go build -buildvcs=false -tags=with_db -o ../adapted ./cmd/wowsimcli)
cp trial/trial_test.go.txt go-trial/sim/mage/trial_test.go
(cd go-trial && go test -buildvcs=false -tags=with_db -count=1 -run '^TestTrialHit$' -v ./sim/mage)
```

The extra test intentionally retains the baseline 1% expectation. Its six failed assertions are recorded in hit.log. Run the CLI probes independently.
