from runinator_sdk import ProviderError, error_dictionary

_dictionary = error_dictionary(__file__)
INVALID_PARAMS = _dictionary["INVALID_PARAMS"]
UNSUPPORTED_ACTION = _dictionary["UNSUPPORTED_ACTION"]
CANCELED = _dictionary["CANCELED"]
TIMEOUT = _dictionary["TIMEOUT"]
NONZERO_EXIT = _dictionary["NONZERO_EXIT"]
WORKSPACE_SAFETY = _dictionary["WORKSPACE_SAFETY"]
REVISION_MISMATCH = _dictionary["REVISION_MISMATCH"]
IO_ERROR = _dictionary["IO_ERROR"]


def translate(error):
    if isinstance(error, ProviderError):
        return error
    if isinstance(error, TimeoutError):
        return TIMEOUT.error(error)
    if isinstance(error, InterruptedError):
        return CANCELED.error(error)
    if isinstance(error, OSError):
        return IO_ERROR.error(error)
    if isinstance(error, RuntimeError):
        return NONZERO_EXIT.error(error)
    if isinstance(error, (ValueError, TypeError, KeyError)):
        return INVALID_PARAMS.error(error)
    return None
