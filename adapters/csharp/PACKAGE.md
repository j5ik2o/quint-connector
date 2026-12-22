# quint-connector for .NET

Check a .NET implementation against a [Quint](https://quint-lang.org)
specification: replay the traces of the specification, and fail at the first
step where the states differ.

| Package | Content |
| ------- | ------- |
| `QuintConnector` | Write the driver that connects your code to the specification. |
| `QuintConnector.Xunit` | Replay traces from an xUnit v3 test. |
| `QuintConnector.Cli` | The `quint-connector` program. `QuintConnector.Xunit` brings it along. |

The [guide](https://github.com/j5ik2o/quint-connector/blob/main/adapters/csharp/README.md)
has the quick start.
