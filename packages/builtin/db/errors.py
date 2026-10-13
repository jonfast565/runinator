from runinator_sdk import ProviderError, error_dictionary

_dictionary = error_dictionary(__file__)
UNSUPPORTED_CALL = _dictionary["UNSUPPORTED_CALL"]
INVALID_ARGUMENT = _dictionary["INVALID_ARGUMENT"]
INVALID_STATEMENT = _dictionary["INVALID_STATEMENT"]
CONNECTION_FAILED = _dictionary["CONNECTION_FAILED"]
DATABASE_MISSING = _dictionary["DATABASE_MISSING"]
STATEMENT_TIMEOUT = _dictionary["STATEMENT_TIMEOUT"]
STATEMENT_FAILED = _dictionary["STATEMENT_FAILED"]
TRANSACTION_FAILED = _dictionary["TRANSACTION_FAILED"]
STATEMENT_CANCELED = _dictionary["STATEMENT_CANCELED"]
EXPORT_FAILED = _dictionary["EXPORT_FAILED"]
UNSUPPORTED_ENGINE = _dictionary["UNSUPPORTED_ENGINE"]


def translate(error):
    if isinstance(error, ProviderError):
        return error
    if isinstance(error, TimeoutError):
        return STATEMENT_TIMEOUT.error(error)
    if isinstance(error, InterruptedError):
        return STATEMENT_CANCELED.error(error)
    if isinstance(error, (ValueError, TypeError, KeyError)):
        return INVALID_ARGUMENT.error(error)
    if type(error).__module__.split(".")[0] in ("apsw", "psycopg", "pymysql"):
        if type(error).__name__ in ("CantOpenError",):
            return DATABASE_MISSING.error(error)
        if (
            (getattr(error, "sqlstate", "") or "").startswith("08")
            or error.args
            and error.args[0] in (2002, 2003, 2005)
        ):
            return CONNECTION_FAILED.error(error)
        return STATEMENT_FAILED.error(error)
    return None
