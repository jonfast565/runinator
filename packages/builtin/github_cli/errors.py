import json

from runinator_sdk import ProviderError, error_dictionary

_dictionary = error_dictionary(__file__)
INVALID_PARAMS = _dictionary["INVALID_PARAMS"]
PROFILE_REQUIRED = _dictionary["PROFILE_REQUIRED"]
COMMAND_REJECTED = _dictionary["COMMAND_REJECTED"]
COMMAND_START = _dictionary["COMMAND_START"]
COMMAND_FAILED = _dictionary["COMMAND_FAILED"]
COMMAND_TIMEOUT = _dictionary["COMMAND_TIMEOUT"]
COMMAND_CANCELED = _dictionary["COMMAND_CANCELED"]
OUTPUT_TOO_LARGE = _dictionary["OUTPUT_TOO_LARGE"]
INVALID_JSON = _dictionary["INVALID_JSON"]
UNSUPPORTED_ACTION = _dictionary["UNSUPPORTED_ACTION"]


def translate(error):
    if isinstance(error, ProviderError):
        return error
    if isinstance(error, json.JSONDecodeError):
        return INVALID_JSON.error(error)
    if isinstance(error, TimeoutError):
        return COMMAND_TIMEOUT.error(error)
    if isinstance(error, InterruptedError):
        return COMMAND_CANCELED.error(error)
    if isinstance(error, OSError):
        return COMMAND_START.error(error)
    if isinstance(error, RuntimeError):
        return COMMAND_FAILED.error(error)
    if isinstance(error, (ValueError, TypeError, KeyError)):
        return INVALID_PARAMS.error(error)
    return None
