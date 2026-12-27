using System.Collections.Generic;
using RealEngine.Internal;

namespace RealEngine;

/// <summary>
/// What should happen, chosen in the inspector: <c>public Event Opened;</c>.
/// The script says when: <c>Opened.Fire();</c>. It is there without <c>new</c>.
/// </summary>
public sealed class Event
{
    readonly List<Data> calls = [];

    public Event() { }

    internal Event(Data chosen)
    {
        if (chosen.Kind == Data.Kinds.List)
            calls = chosen.List;
    }

    /// <summary>Calls the functions that were chosen. They get these values, unless others were typed in.</summary>
    public void Fire(params object[] values)
    {
        foreach (var call in calls)
        {
            if (call["object"].Entity is not { Exists: true } target)
                continue;
            object[] given = call["has_value"].Bool ? [call["value"]] : values;
            Host.Send(target, call["function"].Text, given);
        }
    }
}
