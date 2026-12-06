# import sys
import json
import os
import subprocess

# Using popen
# result = os.popen("pactl list sink-inputs").read()

# Using subprocess (much faster)
env = os.environ.copy()
env["LC_ALL"] = "C"
p = subprocess.run("pactl list sink-inputs".split(), capture_output=True, env=env)
if p.returncode != 0:
    raise RuntimeError(p.stderr.decode())
result = p.stdout.decode()

# Syntax fix
result = result.replace(u"\xa0", " ")  # Broken encoding for spaces
result = result.replace(u"\\\"", "\"")  # Replace escaped double quotes

sinks = dict()

for oline in result.split("\n"):
    if oline == "": continue  # Skip empty lines
    # Indentation indicates the JSON structure
    indent = oline.count('\t')
    line = oline[indent:]
    if indent == 0:  # Get sink name
        sink_name = line.split("#")[-1]
        sinks[sink_name] = {}
    elif indent == 1:  # Get sink object
        if line.startswith("        "):  # Output is over two lines
            sinks[sink_name][name] = sinks[sink_name][name] + " " + line.strip()
        else:
            ii = line.index(":")
            name = line[:ii].strip()
            value = line[ii + 1:].strip()
            sinks[sink_name][name] = value
    elif indent == 2:  # Get sink object properties
        if sinks[sink_name][name] == "":
            sinks[sink_name][name] = {}
        ii = line.index("=")
        sub_name = line[:ii].strip()
        sub_value = line[ii + 1:].strip()
        if len(sub_value) >= 2 and sub_value[0] == sub_value[-1] and sub_value[0] in ("'", '"'):
            sub_value = sub_value[1:-1]
        sinks[sink_name][name][sub_name] = sub_value
    else:  # Unexpected indentation
        raise ValueError("Unexpected line: " + oline)


def app_volumes():
    apps = []
    for index, sink in sinks.items():
        properties = sink.get("Properties", {})
        if not isinstance(properties, dict):
            properties = {}
        name = (
            properties.get("application.name")
            or properties.get("application.process.binary")
            or properties.get("media.name")
            or "Sink Input #" + str(index)
        )
        name = str(name)
        volume = 0.0
        for channel in sink.get("Volume", "").split(","):
            if "%" not in channel:
                continue
            try:
                volume = float(channel.split("/")[1].strip().rstrip("%"))
            except (IndexError, ValueError):
                volume = 0.0
            break
        muted = sink.get("Mute", "no").strip().lower() == "yes"
        try:
            index = int(index)
        except (TypeError, ValueError):
            continue
        apps.append((index, name, volume, muted))
    return apps


if __name__ == "__main__":
    print(json.dumps(sinks, indent=2))
