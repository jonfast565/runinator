from runinator_sdk import ProviderError, error_dictionary

_dictionary = error_dictionary(__file__)
INVALID_PARAMS = _dictionary["INVALID_PARAMS"]


def translate(error):
    if isinstance(error, ProviderError):
        return error
    return (
        INVALID_PARAMS.error(error)
        if isinstance(error, (ValueError, TypeError, KeyError))
        else None
    )
