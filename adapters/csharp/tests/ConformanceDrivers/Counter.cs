using System.Numerics;

namespace ConformanceDrivers;

internal class Counter
{
    public BigInteger Count { get; private set; }

    public virtual void Increment(BigInteger amount) => Count += amount;

    public virtual void Decrement(BigInteger amount) => Count -= amount;
}

/// <summary>Adds one too many, as <c>spec/conformance/README.md</c> defines.</summary>
internal sealed class BrokenCounter : Counter
{
    public override void Increment(BigInteger amount) => base.Increment(amount + 1);
}

/// <summary>Reports an error, as in <c>spec/sidecar-protocol.md</c> §8.3.</summary>
internal sealed class LimitedCounter : Counter
{
    public override void Decrement(BigInteger amount)
    {
        if (amount > Count)
        {
            throw new InvalidOperationException("the counter must not be negative");
        }

        base.Decrement(amount);
    }
}
