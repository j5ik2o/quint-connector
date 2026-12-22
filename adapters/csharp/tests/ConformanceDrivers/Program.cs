using ConformanceDrivers;
using QuintConnector;

// The drivers of spec/conformance/README.md, and other drivers for the tests of the library itself.
switch (args)
{
    case ["counter"]:
        DriverHost.Run(CounterDriver.Config, _ => new CounterDriver(new Counter()));
        break;
    case ["counter", "--broken"]:
        DriverHost.Run(CounterDriver.Config, _ => new CounterDriver(new BrokenCounter()));
        break;
    case ["values"]:
        DriverHost.Run(ValuesDriver.Config, picks => new ValuesDriver(new Values(picks["firstNumber"].AsInteger())));
        break;
    case ["values", "--broken"]:
        DriverHost.Run(ValuesDriver.Config, _ => new ValuesDriver(new Values(0)));
        break;
    case ["limited"]:
        DriverHost.Run(CounterDriver.Config, _ => new CounterDriver(new LimitedCounter()));
        break;
    case ["noisy"]:
        DriverHost.Run(NoisyDriver.Config, _ => new NoisyDriver());
        break;
    case ["hanging", var processIds]:
        DriverHost.Run(CounterDriver.Config, _ => HangingDriver.Init(processIds));
        break;
    case ["hanging-quint", var file, .. var arguments]:
        HangingQuint.Run(file, arguments);
        break;
    default:
        Console.Error.WriteLine("usage: ConformanceDrivers (counter | values) [--broken] | limited | noisy | hanging <file> | hanging-quint <file> <arguments>");
        return 2;
}

return 0;
